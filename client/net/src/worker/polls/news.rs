//! 等服务端通知哪些状态变了，再用原有的查询去取。通知正常时，定时查询只作兜底，隔得很长。
use super::{passing, Duration, Instant, Kind, Polled, Worker};
use crate::worker::fetcher::Ask;
use mw_network::authority::{News, Seen};
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 最近这么久收到过通知回复，就算通知正常。比服务端扣住请求的时间长。
const FRESH: Duration = Duration::from_secs(6);
/// 通知正常时的兜底查询间隔。
const SLOW: Duration = Duration::from_secs(5);
/// 经过网络时，两次通知至少隔这么久；两次催取变过的区块也是。
const WIRE_GAP: Duration = Duration::from_millis(250);
/// 经过网络时一次最多催取这么多个变过的区块，剩下的留到下一轮。
const WIRE_CHUNKS: usize = 12;
/// 记着没取到的区块最多这么多，再多就靠轮流复查。
const MAX_CHANGED: usize = 1024;
/// 有查询迟迟不回时，最多为它推迟这么久。
const SETTLE: Duration = Duration::from_secs(1);
/// 出错后隔这么久再问。
const RETRY: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(in crate::worker) struct NewsState {
    heard: Option<Instant>,
    asked: Option<Instant>,
    not_before: Option<Instant>,
    /// 上次催取变过的区块。
    fetched: Option<Instant>,
    scenes: u64,
    /// 服务端说变到了这个修订、还没取到的区块。
    changed: BTreeMap<ChunkPos, u64>,
}

impl NewsState {
    fn fresh(&self) -> bool {
        self.heard.is_some_and(|t| t.elapsed() < FRESH)
    }
}

impl Worker {
    /// 某类查询现在该隔多久。`quick` 是没有通知时的间隔。
    pub(in crate::worker) fn poll_every(&self, quick: Duration) -> Duration {
        if self.polls.news.fresh() {
            SLOW
        } else {
            quick
        }
    }

    /// 取回来的东西都装好之后才问下一次，免得拿旧状态去问、立刻又被叫醒。
    pub(super) fn ask_news(&mut self) {
        let news = &self.polls.news;
        let early = news.not_before.is_some_and(|t| Instant::now() < t);
        // 还在定时查询时，往返长的线路上总有一个在途，等不到全空的时候：先问了再说。
        let settling = news.heard.is_some_and(|t| t.elapsed() < SETTLE)
            && [Kind::Inventory, Kind::Death, Kind::Chat]
                .iter()
                .any(|&k| !self.polls.idle(k));
        if early || settling || !self.polls.idle(Kind::News) {
            return;
        }
        let seen = Seen {
            inventory: self.inv_rev,
            death: self.death_seen.seq,
            status: Seen::status_of(self.death_seen.status()),
            chat: self.chat_cursor,
            scenes: self.polls.news.scenes,
        };
        self.polls.news.asked = Some(Instant::now());
        let (client, mode) = (self.client.clone(), self.cfg.mode);
        self.polls.start(Kind::News, async move {
            Polled::News(client.wait_news(mode, &seen).await)
        });
    }

    pub(super) fn apply_news(&mut self, news: anyhow::Result<News>) {
        let now = Instant::now();
        let news = match news {
            Ok(news) => news,
            Err(error) => {
                // 连接断没断由别的请求判断；这里只退回定时查询。
                if !passing(&error) {
                    self.polls.news = NewsState::default();
                }
                self.polls.news.heard = None;
                self.polls.news.not_before = Some(now + RETRY);
                return;
            }
        };
        let state = &mut self.polls.news;
        state.heard = Some(now);
        state.scenes = news.scenes;
        // 空的却回得很快：同一张票据在别处也在问，互相顶掉。别两头空转。
        let bumped = news.is_empty() && state.asked.is_some_and(|t| t.elapsed() < SETTLE);
        let wire = !self.client.session().is_local();
        state.not_before = (bumped || wire && !news.is_empty()).then(|| now + WIRE_GAP);
        let past = now - Duration::from_secs(10);
        if news.inventory {
            self.last_inv_at = past;
        }
        if news.life {
            self.last_death_at = past;
        }
        if news.chat {
            self.last_chat_at = past;
        }
        self.polls.news.changed.extend(news.chunks);
        if self.polls.news.changed.len() > MAX_CHANGED {
            self.polls.news.changed.clear();
        }
        self.fetch_changed();
    }

    /// 催取变过的区块，近的先取。经过网络时限量，和轮流复查合起来不超过以前只靠复查时的次数。
    pub(in crate::worker) fn fetch_changed(&mut self) {
        let wire = !self.client.session().is_local();
        let news = &mut self.polls.news;
        let soon = news.fetched.is_some_and(|t| t.elapsed() < WIRE_GAP);
        if news.changed.is_empty() || wire && soon {
            return;
        }
        news.fetched = Some(Instant::now());
        let mut due: Vec<_> = news.changed.keys().copied().collect();
        due.retain(|pos| self.views.contains_key(pos));
        if wire && due.len() > WIRE_CHUNKS {
            if let Some(c) = self.player_chunk() {
                let gap = |a, b| i128::from(a) - i128::from(b);
                due.sort_by_key(|p| {
                    let [x, y, z] = [gap(p.x, c.x), gap(p.y, c.y), gap(p.z, c.z)];
                    x * x + y * y + z * z
                });
            }
            due.truncate(WIRE_CHUNKS);
        }
        for pos in due {
            self.catch_up(pos, false);
        }
    }

    /// 每轮复查远处几个区块。经过网络时让出名额给通知说变过的。
    pub(in crate::worker) fn rotation(&self) -> usize {
        let wire = !self.client.session().is_local();
        if wire && self.polls.news.fresh() {
            16 - WIRE_CHUNKS
        } else {
            16
        }
    }

    /// 手上这份比通知说的旧就再取一次。`landed`：刚装上一份，它可能是变化之前发出的；
    /// 这次再取一定在变化之后，不用再记着。
    pub(in crate::worker) fn catch_up(&mut self, pos: ChunkPos, landed: bool) {
        let Some(&due) = self.polls.news.changed.get(&pos) else {
            return;
        };
        let stale = self
            .views
            .get(&pos)
            .filter(|v| v.scene().revision < due)
            .cloned();
        if landed || stale.is_none() {
            self.polls.news.changed.remove(&pos);
        }
        if let (Some(view), Some(fetcher)) = (stale, &self.fetcher) {
            let _ = fetcher.ask.send(Ask::Refresh(pos, Box::new(view)));
        }
    }

    /// 取失败了：状态还是旧的，隔一会儿再问，别空转。
    pub(super) fn delay_news(&mut self) {
        self.polls.news.not_before = Some(Instant::now() + RETRY);
    }
}
