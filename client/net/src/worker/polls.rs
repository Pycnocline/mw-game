//! 周期性的只读同步放到后台做，主循环不等它们。
//!
//! 高延迟下一个请求就是一个往返。以前这些查询在主循环里挨个做，一圈好几秒：挖放指令排在
//! 后面，位置上报超过服务端租期，反复掉线重连。现在每种同时只有一个在途，回来了再应用。
use super::decks::Decks;
use super::{Duration, Instant, SessionEvent, SessionState, Worker};
use mw_network::authority::{
    ChatBatch, DeathNotice, InvSnapshot, LiveClient, News, RosterSnapshot, WildlifeClient,
    WorkshopMarks,
};
use mw_network::{Mode, RequestError, Transport};
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::future::Future;
use std::sync::Arc;
use tokio::task::JoinSet;

mod news;

/// 多久量一次往返。
const LATENCY_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Wildlife,
    Cargo,
    Decks,
    Chat,
    Roster,
    Inventory,
    Death,
    Latency,
    News,
}

pub(super) enum Polled {
    Wildlife {
        mirror: Box<WildlifeClient>,
        result: anyhow::Result<Vec<ChunkPos>>,
        village: Option<Vec<u8>>,
        deaths: Vec<(u64, u64)>,
    },
    Cargo(Option<WorkshopMarks>),
    Decks(Box<Decks>, Vec<SessionEvent>),
    Chat(anyhow::Result<ChatBatch>),
    Roster(anyhow::Result<RosterSnapshot>),
    Inventory(anyhow::Result<InvSnapshot>),
    Death(anyhow::Result<(DeathNotice, String)>),
    Latency(Option<(Transport, u32)>),
    News(anyhow::Result<News>),
}

#[derive(Default)]
pub(super) struct Polls {
    tasks: JoinSet<(Kind, u64, Polled)>,
    busy: BTreeSet<Kind>,
    /// 生物镜像在外面时作废掉的区块，还回来时补上。
    pub(super) forgotten: Vec<ChunkPos>,
    /// 清空场景后加一，早于它的结果作废。
    pub(super) epoch: u64,
    last_latency: Option<Instant>,
    news: news::NewsState,
}

impl Polls {
    /// 场景清空了：在途的结果和通知进度都作废。
    pub(super) fn restart(&mut self) {
        self.epoch += 1;
        self.forgotten.clear();
        self.news = Default::default();
    }

    fn start(&mut self, kind: Kind, job: impl Future<Output = Polled> + Send + 'static) {
        self.busy.insert(kind);
        let epoch = self.epoch;
        self.tasks.spawn(async move { (kind, epoch, job.await) });
    }

    fn idle(&self, kind: Kind) -> bool {
        !self.busy.contains(&kind)
    }
}

/// 一个查询的种类、发出时的代次和结果。
pub(super) type Landed = Option<(Kind, u64, Polled)>;

/// 后台回来的东西。
pub(super) enum Arrival {
    Poll(Landed),
    Chunk(super::fetcher::Done),
}

/// 忙或超时只是这一次没取到，下一轮再问，不必清空世界重连。
fn passing(error: &anyhow::Error) -> bool {
    matches!(
        RequestError::of(error),
        Some(RequestError::Busy | RequestError::Timeout)
    )
}

async fn latency(client: Arc<LiveClient>, mode: Mode) -> Polled {
    let started = std::time::Instant::now();
    let reply = client.session().probe(mode).await.ok();
    let ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
    Polled::Latency(reply.map(|transport| (transport, ms)))
}

impl Worker {
    /// 到点且空闲的查询发出去。
    pub(super) fn start_polls(&mut self, sync_due: bool) {
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        if sync_due && self.polls.idle(Kind::Wildlife) {
            let job = self.wildlife_job();
            self.polls.start(Kind::Wildlife, job);
        }
        if sync_due && self.polls.idle(Kind::Cargo) {
            if let Some(job) = self.cargo_job() {
                self.polls.start(Kind::Cargo, job);
            }
        }
        if sync_due && self.polls.idle(Kind::Decks) {
            if let Some(job) = self.decks_job() {
                self.polls.start(Kind::Decks, job);
            }
        }
        if self.chat_poll_due() && self.polls.idle(Kind::Chat) {
            let job = self.chat_job();
            self.polls.start(Kind::Chat, job);
        }
        if self.last_roster_at.elapsed() >= super::ROSTER_INTERVAL && self.polls.idle(Kind::Roster)
        {
            self.last_roster_at = Instant::now();
            let c = client.clone();
            self.polls.start(Kind::Roster, async move {
                Polled::Roster(c.fetch_roster(mode).await.map(|(_, v)| v))
            });
        }
        let quick = self.poll_every(super::INV_INTERVAL);
        if self.last_inv_at.elapsed() >= quick && self.polls.idle(Kind::Inventory) {
            self.last_inv_at = Instant::now();
            let c = client.clone();
            self.polls.start(Kind::Inventory, async move {
                Polled::Inventory(c.fetch_inventory(mode).await.map(|(_, v)| v))
            });
        }
        if self.last_death_at.elapsed() >= quick && self.polls.idle(Kind::Death) {
            self.last_death_at = Instant::now();
            let (c, seq) = (client.clone(), self.death_seen.seq);
            self.polls.start(Kind::Death, async move {
                Polled::Death(c.fetch_status(mode, seq).await.map(|(_, n, s)| (n, s)))
            });
        }
        let due = self
            .polls
            .last_latency
            .is_none_or(|t| t.elapsed() >= LATENCY_INTERVAL);
        if due && self.polls.idle(Kind::Latency) {
            self.polls.last_latency = Some(Instant::now());
            self.polls.start(Kind::Latency, latency(client, mode));
        }
        self.ask_news();
    }

    /// 等下一个查询或后台下载回来；一个都没有时一直等。取消安全。
    pub(super) async fn next_landed(&mut self) -> Arrival {
        let chunk = async {
            match self.fetcher.as_mut() {
                Some(fetcher) => fetcher.done.recv().await,
                None => None,
            }
        };
        tokio::select! {
            Some(done) = self.polls.tasks.join_next() => Arrival::Poll(done.ok()),
            Some(done) = chunk => Arrival::Chunk(done),
            else => std::future::pending().await,
        }
    }

    /// 应用已经回来的查询。
    pub(super) async fn finish_polls(&mut self) {
        while let Some(done) = self.polls.tasks.try_join_next() {
            self.land(done.ok()).await;
        }
    }

    /// 应用一个回来的查询；任务崩了时为空。
    pub(super) async fn land(&mut self, done: Landed) {
        let Some((kind, epoch, polled)) = done else {
            self.polls.busy.clear();
            return;
        };
        self.polls.busy.remove(&kind);
        if epoch == self.polls.epoch && self.connected {
            self.apply_polled(polled).await;
        }
    }

    pub(super) async fn apply_polled(&mut self, polled: Polled) {
        match polled {
            Polled::Wildlife {
                mirror,
                result,
                village,
                deaths,
            } => self.apply_wildlife(*mirror, result, village, deaths).await,
            Polled::Cargo(marks) => {
                if let Some(marks) = marks {
                    self.emit(SessionEvent::PipeCargo(marks));
                }
            }
            Polled::Decks(state, events) => {
                self.decks = *state;
                for event in events {
                    self.emit(event);
                }
            }
            Polled::Chat(Ok(batch)) => self.apply_chat_batch(batch),
            Polled::Chat(Err(err)) => {
                self.delay_news();
                if !passing(&err) && self.probe_alive().await.is_err() {
                    self.enter_reconnect(err.to_string());
                }
            }
            Polled::Roster(Ok(snap)) => self.apply_roster(snap),
            Polled::Inventory(Ok(snap)) => self.apply_inventory(snap),
            Polled::Death(Ok((notice, status))) => {
                self.note_status(status);
                self.note_death(notice);
            }
            Polled::Roster(Err(err)) | Polled::Inventory(Err(err)) | Polled::Death(Err(err)) => {
                self.poll_failed(err)
            }
            Polled::Latency(Some((transport, rtt_ms))) => {
                self.emit(SessionEvent::StateChanged(SessionState::Connected {
                    transport,
                    rtt_ms,
                }));
            }
            Polled::Latency(None) => {}
            Polled::News(news) => self.apply_news(news),
        }
    }

    fn poll_failed(&mut self, err: anyhow::Error) {
        self.delay_news();
        if !passing(&err) && !self.stop_on_protocol_error(RequestError::of(&err)) {
            self.enter_reconnect(err.to_string());
        }
    }
}
