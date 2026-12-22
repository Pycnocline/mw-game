//! 后台联机工作线程：持有独立 `tokio` 运行时，调度状态机、区块同步与命令队列。

mod cargo;
mod chat;
#[cfg(test)]
mod chat_tests;
mod chests;
#[cfg(test)]
mod chests_tests;
mod death;
#[cfg(test)]
mod death_tests;
#[cfg(test)]
mod dim_tests;
mod dims;
mod inv;
mod machines;
#[cfg(test)]
mod machines_tests;
mod ops;
mod presence;
#[cfg(test)]
mod resync_tests;
mod vault;
mod wildlife;
mod writes;

mod actors;

use crate::{RemoteChunkSource, RemoteConfig, SessionEvent, SessionState, WorkerMsg};
use mw_network::authority::{AuthorityCommand, ChatKind, LiveClient};
use mw_network::sync::View;
use mw_session::{OpId, Outbox};
use mw_world::{BlockRegistry, ChunkPos};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc as tokio_mpsc;

const INITIAL_BACKOFF_MS: u64 = 500;
const MAX_BACKOFF_MS: u64 = 8_000;
const SYNC_INTERVAL: Duration = Duration::from_millis(250);
const CHAT_POLL_INTERVAL: Duration = Duration::from_millis(200);
const ROSTER_INTERVAL: Duration = Duration::from_secs(1);
const INV_INTERVAL: Duration = Duration::from_millis(250);
const CHUNK_COOLDOWN: Duration = Duration::from_secs(5);
const LOOP_TICK: Duration = Duration::from_millis(20);

struct Worker {
    cfg: RemoteConfig,
    client: LiveClient,
    wildlife: mw_network::authority::WildlifeClient,
    actors: Option<actors::Actors>,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    event_tx: mpsc::Sender<SessionEvent>,
    outbox: Outbox,
    queued_cmds: VecDeque<(crate::PredictionId, AuthorityCommand)>,
    in_flight: Option<writes::Pending>,
    instance: Option<[u8; 16]>,
    collision: BTreeSet<ChunkPos>,
    srv_outbox: Outbox,
    min_server_serial: u64,
    queued_srv_cmds: VecDeque<String>,
    queued_chests: VecDeque<[i32; 3]>,
    queued_machines: VecDeque<[i32; 3]>,
    queued_vault: Option<([i32; 3], Option<crate::PlanAsk>)>,
    pending_chat: VecDeque<(u64, ChatKind, String)>,
    next_chat_id: u64,
    chat_cursor: u64,
    loaded: BTreeSet<ChunkPos>,
    pending_chunks: VecDeque<ChunkPos>,
    views: HashMap<ChunkPos, View>,
    cooldowns: HashMap<ChunkPos, Instant>,
    refresh_start: usize,
    scene_op: u64,
    presence: presence::Updates,
    connected: bool,
    attempt: u32,
    backoff_ms: u64,
    next_retry_at: Option<Instant>,
    last_sync_at: Instant,
    last_chat_at: Instant,
    last_roster_at: Instant,
    last_inv_at: Instant,
    inv_rev: Option<(u64, bool)>,
    last_death_at: Instant,
    death_seen: death::DeathSeen,
}

impl Worker {
    fn new(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        let client = LiveClient::new(cfg.addr, cfg.trust.clone(), cfg.ticket);
        let past = Instant::now() - Duration::from_secs(10);
        Self {
            cfg,
            client,
            wildlife: Default::default(),
            actors: None,
            blocks,
            source,
            event_tx,
            outbox: Outbox::new(),
            srv_outbox: Outbox::new(),
            min_server_serial: 0,
            queued_cmds: VecDeque::new(),
            in_flight: None,
            instance: None,
            collision: BTreeSet::new(),
            queued_srv_cmds: VecDeque::new(),
            queued_chests: VecDeque::new(),
            queued_machines: VecDeque::new(),
            queued_vault: None,
            pending_chat: VecDeque::new(),
            // 新客户端实例不能复用同一玩家在服务端去重缓冲中的旧编号。
            next_chat_id: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64
                | 1,
            chat_cursor: 0,
            loaded: BTreeSet::new(),
            pending_chunks: VecDeque::new(),
            views: HashMap::new(),
            cooldowns: HashMap::new(),
            refresh_start: 0,
            scene_op: 0,
            presence: Default::default(),
            connected: false,
            attempt: 0,
            backoff_ms: INITIAL_BACKOFF_MS,
            next_retry_at: Some(Instant::now()),
            last_sync_at: past,
            last_chat_at: past,
            last_roster_at: past,
            last_inv_at: past,
            inv_rev: None,
            last_death_at: past,
            death_seen: Default::default(),
        }
    }

    fn emit(&self, ev: SessionEvent) {
        let _ = self.event_tx.send(ev);
    }

    fn next_scene_op(&mut self) -> OpId {
        self.scene_op += 1;
        OpId(self.scene_op)
    }

    fn handle_msg(&mut self, msg: WorkerMsg) -> bool {
        match msg {
            WorkerMsg::Disconnect => {
                self.actors = None;
                self.connected = false;
                self.outbox.pause();
                self.srv_outbox.pause();
                self.reset_scenes();
                self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
                    reason: "disconnected".to_owned(),
                }));
                return false;
            }
            WorkerMsg::Reconnect => {
                self.reset_scenes();
                self.reset_actors();
                self.connected = false;
                self.outbox.pause();
                self.srv_outbox.pause();
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = Some(Instant::now());
                self.cooldowns.clear();
                self.emit(SessionEvent::StateChanged(SessionState::Connecting));
            }
            WorkerMsg::SetLoadedChunks(chunks) => {
                let next = chunks.into_iter().collect();
                let old = std::mem::replace(&mut self.loaded, next);
                for pos in old.difference(&self.loaded).copied().collect::<Vec<_>>() {
                    self.invalidate_scene(pos);
                }
            }
            WorkerMsg::QueryChest(pos) => self.enqueue_chest_query(pos),
            WorkerMsg::QueryMachine(pos) => self.enqueue_machine_query(pos),
            WorkerMsg::QueryVault(pos, plan) => self.queued_vault = Some((pos, plan)),
            WorkerMsg::EnableActors(max_chunks, local_kinds, chunks, feed) => {
                self.actors = None;
                self.actors = Some(actors::Actors::new(max_chunks, local_kinds, chunks, feed));
            }
            WorkerMsg::SetActorChunks(chunks) => {
                if let Some(actors) = &mut self.actors {
                    actors.set_chunks(chunks);
                }
            }
            WorkerMsg::DisableActors => self.actors = None,
            WorkerMsg::SendCmd(prediction, cmd) => self
                .queued_cmds
                .push_back((prediction, cmd.into_authority())),
            WorkerMsg::SendChat { serial, .. } | WorkerMsg::SendServerCmd { serial, .. }
                if serial < self.min_server_serial =>
            {
                self.emit(SessionEvent::ChatErr {
                    error: "server restarted, request canceled".to_owned(),
                });
            }
            WorkerMsg::SendChat { kind, text, .. } => self.enqueue_chat(kind, text),
            WorkerMsg::SendServerCmd { line, .. } => self.queued_srv_cmds.push_back(line),
        }
        true
    }
}

pub(super) struct Channels {
    pub(super) req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    pub(super) cmd_rx: tokio_mpsc::UnboundedReceiver<WorkerMsg>,
    pub(super) event_tx: mpsc::Sender<SessionEvent>,
    pub(super) pose_rx: tokio::sync::watch::Receiver<(u64, Option<crate::PlayerPose>)>,
}

pub(crate) fn run(
    cfg: RemoteConfig,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    source: Arc<RemoteChunkSource>,
    channels: Channels,
) {
    let Channels {
        mut req_rx,
        mut cmd_rx,
        event_tx,
        pose_rx,
    } = channels;
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        let _ = event_tx.send(SessionEvent::StateChanged(SessionState::Disconnected {
            reason: "failed to create async runtime".to_owned(),
        }));
        return;
    };
    rt.block_on(async move {
        let mut w = Worker::new(cfg, blocks, source, event_tx);
        w.presence.pose = Some(pose_rx);
        w.emit(SessionEvent::StateChanged(SessionState::Connecting));
        loop {
            while let Ok(msg) = cmd_rx.try_recv() {
                if !w.handle_msg(msg) {
                    w.leave_presence().await;
                    return;
                }
            }
            while let Ok(pos) = req_rx.try_recv() {
                if !w.pending_chunks.contains(&pos) {
                    w.pending_chunks
                        .drain(..w.pending_chunks.len().saturating_sub(255));
                    w.pending_chunks.push_back(pos);
                }
            }
            if !w.connected {
                if let Some(at) = w.next_retry_at {
                    if Instant::now() >= at {
                        w.try_connect().await;
                    }
                }
            } else {
                w.poll_presence().await;
                w.flush_queued_cmds().await;
                if w.connected {
                    w.flush_srv_cmds().await;
                }
                if w.connected {
                    w.flush_chat().await;
                }
                w.flush_window_queries().await;
                if w.connected {
                    w.sync_chunks().await;
                }
                if w.chat_poll_due() {
                    w.poll_chat().await;
                }
                if w.connected && w.last_roster_at.elapsed() >= ROSTER_INTERVAL {
                    w.poll_roster().await;
                }
                if w.connected && w.last_inv_at.elapsed() >= INV_INTERVAL {
                    w.poll_inventory().await;
                }
                if w.connected && w.last_death_at.elapsed() >= INV_INTERVAL {
                    w.poll_death().await;
                }
            }
            tokio::time::sleep(LOOP_TICK).await;
        }
    });
}
