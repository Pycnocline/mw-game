//! 客户端联机会话门面：在独立后台线程运行异步网络协议，对外暴露非阻塞轮询接口。

mod actors;
mod config;
mod source;
mod worker;

pub use config::{negotiate_server_packs, RemoteConfig};
pub use mw_network::authority::WildlifeView;
pub use mw_network::authority::{
    AuthorityCommand, ChatKind, CommandReceipt, HandshakeReply, PackRequirements, RequiredPack,
    RequirementMismatch, SemVer, ServerCommandOutcome, ServerCommandReceipt, ENGINE_VERSION,
};
pub use mw_network::authority::{PlayerPose, VisiblePlayer};
pub use mw_network::dimension::DimScope;
pub use mw_network::sync::SceneDrop;
pub use mw_network::{trust::Trust, Mode, Transport};
pub use mw_session::{OpId, PlayerId};
pub use source::RemoteChunkSource;

pub use actors::{ActorNameTable, ActorSnapshot, ActorStatus, TrackedActor, MAX_ACTOR_CHUNKS};

use mw_world::{BlockRegistry, Chunk, ChunkPos};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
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
    /// 挖掘指定世界坐标的方块。工具与掉落都由服务端按权威背包判定。
    BreakBlock {
        /// 世界方块坐标 `[x, y, z]`。
        pos: [i32; 3],
    },
    /// 拾取地面掉落堆。
    Pickup {
        /// 场景里的掉落编号。
        drop_id: u64,
    },
    /// 背包槽位操作，只作用于自己的服务端背包。种类与槽位含义见 [`AuthorityCommand::Inv`]。
    Inv {
        /// 0 点选、1 拖放、2 快速移动、3 选中快捷栏。
        kind: u8,
        /// 主格号。
        slot: u16,
        /// 副格号，仅拖放用。
        slot2: u16,
        /// 按键。
        button: u8,
        /// 客户端所见的玩家修订，0 表示不核对。
        expect_rev: u64,
    },
}

impl SessionCmd {
    pub(crate) fn into_authority(self) -> AuthorityCommand {
        match self {
            Self::PlaceBlock { pos, block } => AuthorityCommand::PlaceBlock { pos, block },
            // 命中面服务端不用于挖掘，这里固定取顶面；区块修订 0 表示不核对。
            Self::BreakBlock { pos } => AuthorityCommand::Break {
                pos,
                face: 2,
                expect_chunk_rev: 0,
            },
            Self::Pickup { drop_id } => AuthorityCommand::Pickup {
                drop_id,
                expect_drop_rev: 0,
            },
            Self::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            } => AuthorityCommand::Inv {
                kind,
                slot,
                slot2,
                button,
                expect_rev,
            },
        }
    }
}

mod event;
pub use event::{CommandFailure, PredictionId, SessionEvent};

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
    pose: tokio::sync::watch::Sender<(u64, Option<PlayerPose>)>,
    spawn_serial: AtomicU64,
    cmd_tx: tokio_mpsc::UnboundedSender<WorkerMsg>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    actors: actors::ActorFeed,
    _worker: Option<JoinHandle<()>>,
    prediction: AtomicU64,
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
                    },
                )
            })
            .ok();
        Self {
            source,
            pose,
            spawn_serial: AtomicU64::new(0),
            cmd_tx,
            event_rx: Mutex::new(event_rx),
            actors: actors::ActorFeed::default(),
            _worker: worker,
            prediction: AtomicU64::new(0),
        }
    }

    /// 获取可注入 `VoxelGame::open_remote` 的远程区块源句柄。
    pub fn chunk_source(&self) -> Arc<RemoteChunkSource> {
        Arc::clone(&self.source)
    }

    /// 为预测分配本地号再异步入队。入队失败只撤销本次本地预测。
    pub fn send(&self, cmd: SessionCmd) -> Option<PredictionId> {
        let last = self
            .prediction
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        let prediction = PredictionId(NonZeroU64::new(last + 1)?);
        self.cmd_tx.send(WorkerMsg::SendCmd(prediction, cmd)).ok()?;
        Some(prediction)
    }

    /// 位姿只保留最新一份，不与可靠命令共用排队额度。失去碰撞基线时传空。
    pub fn set_pose(&self, pose: Option<PlayerPose>) {
        self.pose
            .send_replace((self.spawn_serial.load(Ordering::Relaxed), pose));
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
            if matches!(ev, SessionEvent::Spawn { .. }) {
                self.spawn_serial.fetch_add(1, Ordering::Relaxed);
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
