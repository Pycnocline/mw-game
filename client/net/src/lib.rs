//! 客户端联机会话门面：在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口。

mod actors;
mod config;
mod signin;
mod source;
mod trail;
mod worker;

pub use config::{negotiate_server_packs, RemoteConfig};
pub use mw_network::authority::WildlifeView;
pub use mw_network::authority::{
    Aboard, CargoMark, DeckChange, DeckList, FrameStamp, LiftDir, MotionMode, MotionState,
    MoveMeta, PlayerPose, VisiblePlayer,
};
pub use mw_network::authority::{
    AuthorityCommand, ChatKind, CommandReceipt, HandshakeReply, PackRequirements, RequiredPack,
    RequirementMismatch, SemVer, ServerCommandOutcome, ServerCommandReceipt, ENGINE_VERSION,
    LOOK_NONE,
};
pub use mw_network::authority::{Motion, VehicleAsk, VehicleFrame, MAX_MOTIONS};
pub use mw_network::dimension::DimScope;
pub use mw_network::sync::SceneDrop;
pub use mw_network::traffic::{Tally, Traffic};
pub use mw_network::{trust::Trust, Mode, Transport};
pub use mw_session::{OpId, PlayerId};
pub use signin::{
    check_build, check_token, server_fingerprint, sign_in, AuthError, Kind, Request, SignInError,
};
pub use source::RemoteChunkSource;
pub use trail::Correction;

pub use actors::{ActorNameTable, ActorSnapshot, ActorStatus, TrackedActor, MAX_ACTOR_CHUNKS};

use mw_world::{BlockRegistry, Chunk, ChunkPos};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use tokio::sync::mpsc as tokio_mpsc;

/// 联机会话连接状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionState {
    /// 正在执行首次加密握手。
    Connecting,
    /// 已建立可用连接。
    Connected {
        /// 当前选中的加密传输协议。
        transport: Transport,
        /// 最近一次探测的往返耗时（毫秒）。
        rtt_ms: u32,
    },
    /// 连接中断，正在按指数退避自动重连。
    Reconnecting {
        /// 当前已失败的重连尝试次数。
        attempt: u32,
        /// 下次重连前等待的退避时间（毫秒）。
        backoff_ms: u64,
        /// 最近一次连接失败原因。
        last_error: String,
    },
    /// 会话已断开（如用户主动断开）。
    Disconnected {
        /// 断开原因描述。
        reason: String,
    },
}

/// 在线玩家摘要信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerInfo {
    /// 权威玩家编号。
    pub id: PlayerId,
}

mod cmd;
mod cmd_craft;
#[cfg(test)]
mod cmd_craft_tests;
mod cmd_life;
#[cfg(test)]
mod cmd_life_tests;
#[cfg(test)]
mod cmd_tests;
pub use cmd::SessionCmd;
pub use mw_network::authority::{Carried, DraftNames, GearOp};
pub use mw_network::authority::{
    PlanAsk, RemoteLine, RemotePlan, TerminalView, VaultOp, MAX_ORDER_QTY, VAULT_CURSOR,
};
pub use mw_network::authority::{
    RemoteCabinet, RemoteCard, RemoteDisk, RemoteNamed, RemotePage, RemoteProvider,
};
/// 一次存取最多的件数。
pub const MAX_MOVE_QTY: u32 = mw_network::authority::MAX_MOVE_QTY;

mod event;
mod session_craft;
mod session_life;
mod session_move;
mod session_vehicle;
pub use event::{CommandFailure, PredictionId, SessionEvent};

pub(crate) use worker::WorkerMsg;

/// 面向主线程的无阻塞联机会话句柄。
pub struct NetSession {
    source: Arc<RemoteChunkSource>,
    pose: tokio::sync::watch::Sender<(u64, Option<PlayerPose>)>,
    walk: session_move::Walk,
    vehicles: tokio::sync::watch::Sender<Option<VehicleAsk>>,
    motions: tokio::sync::watch::Sender<Vec<[i32; 3]>>,
    spawn_serial: AtomicU64,
    chunk_update_seq: AtomicU64,
    cmd_tx: tokio_mpsc::UnboundedSender<WorkerMsg>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    actors: actors::ActorFeed,
    _worker: Option<JoinHandle<()>>,
    prediction: AtomicU64,
    traffic: Arc<OnceLock<Arc<Traffic>>>,
}

impl NetSession {
    /// 创建远程区块源并启动后台联机线程，立即开始加密握手。
    pub fn connect(cfg: RemoteConfig, blocks: Arc<dyn BlockRegistry + Send + Sync>) -> Self {
        let (source, req_rx) = RemoteChunkSource::pair();
        Self::connect_with_source(cfg, blocks, source, req_rx)
    }

    /// 使用外部预创建的 [`RemoteChunkSource`] 启动后台联机线程（便于先构造 `VoxelGame::open_remote`）。
    pub fn connect_with_source(
        cfg: RemoteConfig,
        blocks: Arc<dyn BlockRegistry + Send + Sync>,
        source: Arc<RemoteChunkSource>,
        req_rx: tokio_mpsc::UnboundedReceiver<ChunkPos>,
    ) -> Self {
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::channel();
        let src = Arc::clone(&source);
        let (pose, pose_rx) = tokio::sync::watch::channel((0, None));
        let (walk, trail_rx) = session_move::Walk::new();
        let (vehicles, vehicle_rx) = tokio::sync::watch::channel(None);
        let (motions, motion_rx) = tokio::sync::watch::channel(Vec::new());
        let traffic = Arc::<OnceLock<_>>::default();
        let shared = Arc::clone(&traffic);
        let worker = std::thread::Builder::new()
            .name("mw-net".into())
            .spawn(move || {
                worker::run(
                    cfg,
                    blocks,
                    src,
                    worker::Channels {
                        req_rx,
                        cmd_rx,
                        event_tx,
                        pose_rx,
                        trail_rx,
                        vehicle_rx,
                        motion_rx,
                        traffic: shared,
                    },
                )
            })
            .ok();
        Self {
            source,
            pose,
            walk,
            vehicles,
            motions,
            spawn_serial: AtomicU64::new(0),
            chunk_update_seq: AtomicU64::new(0),
            cmd_tx,
            event_rx: Mutex::new(event_rx),
            actors: actors::ActorFeed::default(),
            _worker: worker,
            prediction: AtomicU64::new(0),
            traffic,
        }
    }

    /// 获取可注入 `VoxelGame::open_remote` 的远程区块源句柄。
    pub fn chunk_source(&self) -> Arc<RemoteChunkSource> {
        Arc::clone(&self.source)
    }

    /// 收发统计，供开发者工具取用。后台线程还没建好会话时为 `None`。
    pub fn traffic(&self) -> Option<Arc<Traffic>> {
        self.traffic.get().cloned()
    }

    /// 为预测分配本地号再异步入队。入队失败只撤销本次本地预测。
    pub fn send(&self, cmd: SessionCmd) -> Option<PredictionId> {
        let last = self
            .prediction
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        let prediction = PredictionId(NonZeroU64::new(last + 1)?);
        self.cmd_tx.send(WorkerMsg::SendCmd(prediction, cmd)).ok()?;
        self.walk.asked(prediction);
        Some(prediction)
    }

    /// 异步发送一条普通聊天消息至服务端广播通道。
    pub fn send_chat(&self, text: impl Into<String>) {
        self.send_chat_with_kind(ChatKind::Say, text);
    }

    /// 异步发送指定类别（发言或 `/me` 动作）的聊天消息至服务端广播通道。
    pub fn send_chat_with_kind(&self, kind: ChatKind, text: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendChat {
            serial: self.spawn_serial.load(Ordering::Relaxed),
            kind,
            text: text.into(),
        });
    }

    /// 异步提交一条服务端斜杠命令（如 `"/setblock 1 2 3 base:stone"`），由服务端逐项鉴权执行。
    pub fn send_server_command(&self, line: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendServerCmd {
            serial: self.spawn_serial.load(Ordering::Relaxed),
            line: line.into(),
        });
    }

    /// 异步查询某坐标处容器的权威内容，结果以 [`SessionEvent::ChestContents`] 或
    /// [`SessionEvent::ChestQueryFailed`] 回到 [`Self::poll_events`]。坐标须在已授权区块内。
    pub fn query_chest(&self, pos: [i32; 3]) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryChest(pos));
    }

    /// 异步查询某坐标处机器的权威窗口内容，结果以 [`SessionEvent::MachineContents`] 或
    /// [`SessionEvent::MachineQueryFailed`] 回到 [`Self::poll_events`]。坐标须在已授权区块内。
    pub fn query_machine(&self, pos: [i32; 3]) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryMachine(pos));
    }

    /// 异步查询某坐标处库网终端的内容，结果以 [`SessionEvent::VaultContents`] 或
    /// [`SessionEvent::VaultQueryFailed`] 回到 [`Self::poll_events`]。只保留最新一次请求。
    /// `plan` 要求服务端顺带算一份下单计划。
    pub fn query_vault(&self, pos: [i32; 3], plan: Option<PlanAsk>) {
        let _ = self.cmd_tx.send(WorkerMsg::QueryVault(pos, plan));
    }

    /// 同步客户端当前已加载区块集合，供后台轮询增量更新。
    pub fn set_loaded_chunks(&self, chunks: Vec<ChunkPos>) {
        let ack_seq = self.chunk_update_seq.load(Ordering::Relaxed);
        let _ = self
            .cmd_tx
            .send(WorkerMsg::SetLoadedChunks { chunks, ack_seq });
    }

    /// 非阻塞排空当前所有已到达的联机事件。
    pub fn poll_events(&self) -> Vec<SessionEvent> {
        let Ok(rx) = self.event_rx.lock() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(mut ev) = rx.try_recv() {
            self.track_walk(&mut ev);
            match &ev {
                SessionEvent::Spawn { .. } => {
                    self.spawn_serial.fetch_add(1, Ordering::Relaxed);
                }
                SessionEvent::ChunkUpdated { .. } => {
                    self.chunk_update_seq.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
            out.push(ev);
        }
        out
    }

    /// 主动重置退避并立即重新连接服务端。
    pub fn reconnect(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::Reconnect);
    }

    /// 主动断开会话并停止后台工作线程。
    pub fn disconnect(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::Disconnect);
    }
}

impl Drop for NetSession {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WorkerMsg::Disconnect);
    }
}
