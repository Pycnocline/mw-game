//! 后台联机工作线程：持有独立 `tokio` 运行时，调度状态机、区块同步与命令队列。

mod actors;
mod cargo;
mod chat;
#[cfg(test)]
mod chat_tests;
mod chests;
#[cfg(test)]
mod chests_tests;
mod chunks;
#[cfg(test)]
mod chunks_tests;
mod death;
#[cfg(test)]
mod death_tests;
mod decks;
#[cfg(test)]
mod dim_tests;
mod dims;
mod fetcher;
mod helm;
mod install;
mod inv;
mod machines;
#[cfg(test)]
mod machines_tests;
mod motions;
mod ops;
mod polls;
mod presence;
mod presence_meta;
#[cfg(test)]
mod resync_tests;
mod run;
mod vault;
mod vehicles;
mod wildlife;
mod writes;

pub(crate) use run::{run, Channels};

use crate::{
    ActorNameTable, PlanAsk, PredictionId, RemoteChunkSource, RemoteConfig, SessionCmd,
    SessionEvent, SessionState,
};
use mw_network::authority::{AuthorityCommand, ChatKind, LiveClient};
use mw_network::sync::View;
use mw_session::Outbox;
use mw_world::{BlockRegistry, ChunkPos};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::AtomicU64;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tokio::sync::mpsc as tokio_mpsc;

pub(crate) enum WorkerMsg {
    SendCmd(PredictionId, SessionCmd),
    SendChat {
        serial: u64,
        kind: ChatKind,
        text: String,
    },
    SendServerCmd {
        serial: u64,
        line: String,
    },
    SetLoadedChunks {
        chunks: Vec<ChunkPos>,
        ack_seq: u64,
    },
    RefreshChunks(Vec<ChunkPos>),
    QueryChest([i32; 3]),
    QueryMachine([i32; 3]),
    QueryVault([i32; 3], Option<PlanAsk>),
    EnableActors(
        usize,
        ActorNameTable,
        Vec<ChunkPos>,
        crate::actors::ActorFeed,
    ),
    SetActorChunks(Vec<ChunkPos>),
    DisableActors,
    Hold(bool),
    /// 先把已经交来的操作发完再断开。
    Finish,
    Reconnect,
    Disconnect,
}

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
    client: Arc<LiveClient>,
    /// 主循环跑起来后才有；测试直接驱动时为空。
    fetcher: Option<fetcher::Fetcher>,
    polls: polls::Polls,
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
    urgent: BTreeSet<ChunkPos>,
    queued_vault: Option<([i32; 3], Option<crate::PlanAsk>)>,
    pending_chat: VecDeque<(u64, ChatKind, String)>,
    next_chat_id: u64,
    chat_cursor: u64,
    loaded: BTreeSet<ChunkPos>,
    /// 场景读取回复到了，但早于这个操作号的一律不装。
    barriers: HashMap<ChunkPos, u64>,
    views: HashMap<ChunkPos, View>,
    cooldowns: HashMap<ChunkPos, (Instant, chunks::CooldownKind)>,
    server_chunk_center: Option<ChunkPos>,
    chunk_update_seq: u64,
    pending_installs: HashMap<ChunkPos, u64>,
    refresh_start: usize,
    far_start: usize,
    /// 服务端开放的区块范围。
    view: [u8; 2],
    /// 握手收到的服务端模拟距离上限（0 表示尚未收到）。
    sim_cap: Arc<std::sync::atomic::AtomicU8>,
    scene_op: Arc<AtomicU64>,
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
    decks: decks::Decks,
    rejected: Option<String>,
    /// 宿主暂停了：操作先留着不发，在场上报和区块同步照常。
    held: bool,
}

impl Worker {
    #[cfg(test)]
    fn new(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        Self::over(cfg.open(), blocks, source, event_tx)
    }

    fn over(
        (cfg, client): crate::config::Opened,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        event_tx: mpsc::Sender<SessionEvent>,
    ) -> Self {
        let past = Instant::now() - Duration::from_secs(10);
        Self {
            cfg,
            client: Arc::new(client),
            fetcher: None,
            polls: Default::default(),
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
            urgent: BTreeSet::new(),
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
            barriers: HashMap::new(),
            views: HashMap::new(),
            cooldowns: HashMap::new(),
            server_chunk_center: None,
            chunk_update_seq: 0,
            pending_installs: HashMap::new(),
            refresh_start: 0,
            far_start: 0,
            view: mw_network::authority::DEFAULT_VIEW,
            sim_cap: Arc::new(std::sync::atomic::AtomicU8::new(0)),
            scene_op: Default::default(),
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
            decks: Default::default(),
            rejected: None,
            held: false,
        }
    }

    fn emit(&self, ev: SessionEvent) {
        let _ = self.event_tx.send(ev);
    }

    fn handle_msg(&mut self, msg: WorkerMsg) -> bool {
        match msg {
            WorkerMsg::Disconnect | WorkerMsg::Finish => {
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
            WorkerMsg::SetLoadedChunks { chunks, ack_seq } => {
                self.apply_loaded_chunks(chunks, ack_seq);
            }
            WorkerMsg::RefreshChunks(chunks) => self.urgent.extend(chunks),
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
            WorkerMsg::Hold(held) => self.held = held,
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
