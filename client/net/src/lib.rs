//! 客户端联机会话门面：在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口。

mod actors;
mod config;
mod source;
mod worker;

pub use config::{negotiate_server_packs, RemoteConfig};
pub use mw_network::authority::{
    AuthorityCommand, ChatKind, CommandReceipt, HandshakeReply, PackRequirements, RequiredPack,
    RequirementMismatch, SemVer, ServerCommandOutcome, ServerCommandReceipt, ENGINE_VERSION,
};
pub use mw_network::{trust::Trust, Mode, Transport};
pub use mw_session::{OpId, PlayerId};
pub use source::RemoteChunkSource;

pub use actors::{ActorNameTable, ActorSnapshot, ActorStatus, TrackedActor, MAX_ACTOR_CHUNKS};

use mw_world::{BlockRegistry, Chunk, ChunkPos};
use std::sync::{mpsc, Arc, Mutex};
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

/// 由主线程提交给联机工作线程的命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionCmd {
    /// 在指定世界坐标放置稳定方块名对应的方块。
    PlaceBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
        /// 稳定方块注册名（如 `"base:stone"`）。
        block: String,
    },
    /// 破坏指定世界坐标的方块（等价于放置 `"base:air"`）。
    BreakBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
    },
}

impl SessionCmd {
    pub(crate) fn into_authority(self) -> AuthorityCommand {
        match self {
            Self::PlaceBlock { pos, block } => AuthorityCommand::PlaceBlock { pos, block },
            Self::BreakBlock { pos } => AuthorityCommand::PlaceBlock {
                pos,
                block: "base:air".to_owned(),
            },
        }
    }
}

/// 由后台联机工作线程发回主线程的事件。
#[derive(Clone, Debug)]
pub enum SessionEvent {
    /// 进服前玩法包清单与底座版本握手通过。
    HandshakeAccepted {
        /// 完成握手的加密传输协议。
        transport: Transport,
        /// 服务端权威必需玩法包清单。
        requirements: PackRequirements,
    },
    /// 进服前玩法包清单或底座版本不匹配，已拒绝进入世界。
    HandshakeRejected {
        /// 结构化拒绝原因。
        mismatch: RequirementMismatch,
        /// 服务端权威必需玩法包清单。
        server: PackRequirements,
    },
    /// 连接状态发生变更。
    StateChanged(SessionState),
    /// 远端区块快照或增量更新已到达。
    ChunkUpdated {
        /// 区块坐标。
        pos: ChunkPos,
        /// 服务端发布的场景修订号。
        revision: u64,
        /// 最新权威区块数据。
        chunk: Chunk,
    },
    /// 在线玩家列表刷新。
    Roster {
        /// 服务端当前发布的场景修订号。
        revision: u64,
        /// 当前活跃玩家列表。
        players: Vec<PlayerInfo>,
    },
    /// 权威命令已确认生效。
    CommandAck {
        /// 幂等操作编号。
        op: OpId,
        /// 服务端返回的回执。
        receipt: CommandReceipt,
    },
    /// 权威命令被拒绝，或回执过期、执行结果无法确认。
    CommandErr {
        /// 幂等操作编号。
        op: OpId,
        /// 错误说明。
        error: String,
    },
    /// 服务端广播的聊天消息。
    ChatMessage {
        /// 服务端单调递增的消息序号。
        seq: u64,
        /// 发送者已验玩家编号。
        sender: PlayerId,
        /// 消息类别（发言/动作/系统）。
        kind: ChatKind,
        /// UTF-8 消息正文。
        text: String,
    },
    /// 服务端聊天发送被拒绝。
    ChatErr {
        /// 失败原因说明。
        error: String,
    },
    /// 服务端斜杠命令执行回执。
    ServerCommandResult {
        /// 幂等操作编号。
        op: OpId,
        /// 是否成功被服务端受理（含受控待交接）。
        ok: bool,
        /// 相关修订号或序号。
        revision: u64,
        /// 服务端返回的结果说明。
        message: String,
    },
}

pub(crate) enum WorkerMsg {
    SendCmd(SessionCmd),
    SendChat { kind: ChatKind, text: String },
    SendServerCmd(String),
    SetLoadedChunks(Vec<ChunkPos>),
    EnableActors(usize, ActorNameTable, Vec<ChunkPos>, actors::ActorFeed),
    SetActorChunks(Vec<ChunkPos>),
    DisableActors,
    Reconnect,
    Disconnect,
}

/// 面向主线程的无阻塞联机会话句柄。
pub struct NetSession {
    source: Arc<RemoteChunkSource>,
    cmd_tx: tokio_mpsc::UnboundedSender<WorkerMsg>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    actors: actors::ActorFeed,
    _worker: Option<JoinHandle<()>>,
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
        let worker = std::thread::Builder::new()
            .name("mw-net".into())
            .spawn(move || worker::run(cfg, blocks, src, req_rx, cmd_rx, event_tx))
            .ok();
        Self {
            source,
            cmd_tx,
            event_rx: Mutex::new(event_rx),
            actors: actors::ActorFeed::default(),
            _worker: worker,
        }
    }

    /// 获取可注入 `VoxelGame::open_remote` 的远程区块源句柄。
    pub fn chunk_source(&self) -> Arc<RemoteChunkSource> {
        Arc::clone(&self.source)
    }

    /// 异步提交一条玩家操作命令（经 `Outbox` 分配或排队，断线重连后幂等重发）。
    pub fn send(&self, cmd: SessionCmd) {
        let _ = self.cmd_tx.send(WorkerMsg::SendCmd(cmd));
    }

    /// 异步发送一条普通聊天消息至服务端广播通道。
    pub fn send_chat(&self, text: impl Into<String>) {
        self.send_chat_with_kind(ChatKind::Say, text);
    }

    /// 异步发送指定类别（发言或 `/me` 动作）的聊天消息至服务端广播通道。
    pub fn send_chat_with_kind(&self, kind: ChatKind, text: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendChat {
            kind,
            text: text.into(),
        });
    }

    /// 异步提交一条服务端斜杠命令（如 `"/setblock 1 2 3 base:stone"`），由服务端逐项鉴权执行。
    pub fn send_server_command(&self, line: impl Into<String>) {
        let _ = self.cmd_tx.send(WorkerMsg::SendServerCmd(line.into()));
    }

    /// 同步客户端当前已加载区块集合，供后台轮询增量更新。
    pub fn set_loaded_chunks(&self, chunks: Vec<ChunkPos>) {
        let _ = self.cmd_tx.send(WorkerMsg::SetLoadedChunks(chunks));
    }

    /// 非阻塞排空当前所有已到达的联机事件。
    pub fn poll_events(&self) -> Vec<SessionEvent> {
        let Ok(rx) = self.event_rx.lock() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(ev) = rx.try_recv() {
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
