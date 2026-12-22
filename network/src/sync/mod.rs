//! 只读玩家视野。一次请求在选定的加密连接上提交，票据只交宿主验证。
//! 一个操作号对应一个区块及其可见实体的同一版本。跨传输重试需保留原操作号和原缓存。
#![deny(missing_docs)]
mod actor_client;
mod actors;
mod actors_net;
pub(crate) mod batch;
mod contention;
mod decode;
mod partition;
mod partition_net;
mod publication;
mod receive;
mod reply;

use crate::dimension::{DimGate, DimScope, MAX_SCOPE_BYTES};
pub use actor_client::ActorClient;
pub use actors::{delta_to_wire, ActorPublication, MAX_REPLY_BYTES};
pub(crate) use actors_net::ACTOR_REQUEST;
pub use actors_net::{sync_actors, sync_actors_with, ActorSyncService};
use anyhow::{anyhow, bail, ensure, Context, Result};
pub use batch::MAX_BATCH;
pub use contention::SceneLocks;
pub use decode::SceneDrop;
pub use mw_runtime::NameTable as ActorNameTable;
use mw_session::{Admit, Config, LedgerConfig, OpId, Phase, PlayerId, ReceiptLedger, Server};
pub use mw_wire::WireActorDelta;
use mw_wire::{Kind, MAX_FRAME};
use mw_world::ChunkPos;
pub use partition::{
    Access as PartAccess, Event as PartEvent, Frame as PartFrame, History as PartHistory,
    HistoryConfig as PartHistoryConfig, HistoryStats as PartHistoryStats, Mirror as PartMirror,
    Op as PartOp, PageResult as PartPageResult, Pose as PartPose, Read as PartRead,
    Refuse as PartRefuse, SnapKey as PartSnapKey, SnapshotId as PartSnapshotId,
    SnapshotStore as PartSnapshotStore, Stage as PartStage, StoreConfig as PartStoreConfig,
    StoreStats as PartStoreStats, Subscriptions as PartSubscriptions, Synced as PartSynced,
    Tracked as PartTracked, Version as PartVersion, DEFAULT_GONE_CAP as PART_GONE_CAP,
};
pub(crate) use partition_net::REQUEST as PARTITION_REQUEST;
pub use partition_net::{
    decode_reply as part_decode_reply, encode_request as part_encode_request,
    encode_scoped_request as part_encode_scoped_request, sync_partition, sync_partition_scoped,
    sync_partition_with, ChunkReply as PartChunkReply, Item as PartItem, PartClient, PartReport,
    PartRequest, PartitionConfig, PartitionService, PartitionStats, Payload as PartPayload,
    Reply as PartReply, Status as PartStatus, TableUpdate as PartTableUpdate,
};
pub use publication::{Entity, Publication, Scene};
pub use receive::{Client, View};

/// 解一份场景回复；`base` 须是请求时报过摘要的那个视图。
pub(crate) fn decode_scene(
    bytes: &[u8],
    pos: ChunkPos,
    base: Option<&View>,
    blocks: &dyn mw_world::BlockRegistry,
) -> Result<(crate::snapshot::Transfer, View)> {
    decode::decode(bytes, pos, base, blocks, None)
}
pub(crate) use reply::SceneReply;
pub use reply::SceneReplyMetrics;
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::io::{AsyncRead, AsyncReadExt};

pub(crate) const REQUEST: &[u8; 4] = b"MWP1";
const MAX_REPLY: usize = 32 + 4 * (MAX_FRAME + 4);
const MAX_QUERY: usize = 80 + MAX_SCOPE_BYTES;
// 仅拆分场景会话锁。两个传输按相同的权威玩家号路由，所有分片仍受同一个账本约束。
const SESSION_SHARDS: usize = 16;

fn wire<T>(r: std::result::Result<T, mw_wire::WireError>) -> Result<T> {
    r.map_err(|e| anyhow!("invalid scene frame {e:?}"))
}

type Authorize = dyn Fn(&[u8; 32], ChunkPos) -> Option<(PlayerId, u64)> + Send + Sync;
type Source = dyn Fn(PlayerId, ChunkPos) -> Option<Publication> + Send + Sync;

/// 宿主验证玩家票据和当前位置的可见性。所有连接共享按玩家分开的重试回执。
pub struct SyncService {
    started: Instant,
    sessions: [Mutex<Server>; SESSION_SHARDS],
    locks: Arc<SceneLocks>,
    replies: Arc<SceneReplyMetrics>,
    authorize: Box<Authorize>,
    source: Box<Source>,
    subscription: Box<dyn Fn(PlayerId, ChunkPos) -> Option<u64> + Send + Sync>,
    gate: Arc<DimGate>,
}
impl SyncService {
    /// 鉴权函数每次都须校验完整票据及读取权限，返回权威玩家号和恢复代次。
    /// 代次由宿主分配，不能从玩家自报编号推导。每个世界使用独立服务。
    /// 发布函数只读取已有的不可变场景，不能阻塞或修改世界。
    pub fn new(
        authorize: impl Fn(&[u8; 32], ChunkPos) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
        source: impl Fn(PlayerId, ChunkPos) -> Option<Publication> + Send + Sync + 'static,
    ) -> Self {
        Self::with_ledger(
            authorize,
            source,
            ReceiptLedger::new(LedgerConfig::default()),
        )
    }
    /// 用宿主提供的回执账本启动场景同步。场景和命令可共用预算，各自维护操作号。
    pub fn with_ledger(
        authorize: impl Fn(&[u8; 32], ChunkPos) -> Option<(PlayerId, u64)> + Send + Sync + 'static,
        source: impl Fn(PlayerId, ChunkPos) -> Option<Publication> + Send + Sync + 'static,
        ledger: Arc<ReceiptLedger>,
    ) -> Self {
        let config = Config {
            window: 16,
            ..Config::default()
        };
        Self {
            started: Instant::now(),
            locks: Arc::default(),
            replies: Arc::default(),
            sessions: std::array::from_fn(|_| {
                Mutex::new(Server::with_ledger(config, ledger.clone(), 0))
            }),
            authorize: Box::new(authorize),
            source: Box::new(source),
            subscription: Box::new(|_, _| Some(1)),
            gate: Arc::default(),
        }
    }
    /// 换用宿主共享的维度门禁。默认门禁只认主维度、代次 0，适合不换维度的静态发布。
    pub fn with_gate(mut self, gate: Arc<DimGate>) -> Self {
        self.gate = gate;
        self
    }
    pub(crate) fn with_subscription(
        mut self,
        subscription: impl Fn(PlayerId, ChunkPos) -> Option<u64> + Send + Sync + 'static,
    ) -> Self {
        self.subscription = Box::new(subscription);
        self
    }
    /// 场景会话锁计数。通过该句柄可区分场景服务与回执账本的锁竞争。
    pub fn lock_metrics(&self) -> Arc<SceneLocks> {
        self.locks.clone()
    }

    /// 读取未发送完毕的场景回复字节，包含已被回执缓存淘汰的在途数据。
    pub fn reply_metrics(&self) -> Arc<SceneReplyMetrics> {
        self.replies.clone()
    }

    pub(crate) fn high_water(&self, player: PlayerId) -> Result<OpId> {
        Ok(self.sessions(player)?.operations().high_water(player))
    }

    fn sessions(&self, player: PlayerId) -> Result<std::sync::MutexGuard<'_, Server>> {
        self.locks
            .acquire(&self.sessions[player.0 as usize % SESSION_SHARDS])
            .map_err(|_| anyhow!("session state unavailable"))
    }
    /// 不走回执账本的只读场景：鉴权后按手里版本给出整帧、差量或“没变”。
    pub(crate) fn snapshot(
        &self,
        ticket: &[u8; 32],
        pos: ChunkPos,
        base: [u8; 32],
    ) -> Option<Arc<[u8]>> {
        let (player, _) = (self.authorize)(ticket, pos)?;
        (self.subscription)(player, pos)?;
        let publication = (self.source)(player, pos).filter(|p| p.pos() == pos)?;
        // 回执路径的回复带四字节总长，成批回复自己记长度。
        Some(publication.reply(base)[4..].into())
    }
    pub(crate) async fn respond(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<SceneReply> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let len = reader.read_u32_le().await? as usize;
        ensure!(len <= MAX_QUERY, "oversized scene request");
        let mut request = vec![0; len];
        reader.read_exact(&mut request).await?;
        let (_, kind, mut payload) = wire(mw_wire::open(&request))?;
        ensure!(kind == Kind::Request && payload.len() > 52, "invalid query");
        let op = OpId(u64::from_le_bytes(take(&mut payload)?));
        let [x, y, z] = [
            take(&mut payload)?,
            take(&mut payload)?,
            take(&mut payload)?,
        ]
        .map(i32::from_le_bytes);
        let pos = ChunkPos::new(x, y, z);
        let base = take::<32>(&mut payload)?;
        let scope = DimScope::decode(payload)?;
        let (player, generation) = (self.authorize)(&ticket, pos).context("access denied")?;
        // 作用域已并入请求字节与摘要；不符的请求在进入会话门禁前拒绝，不留回执。
        self.gate
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        // 校验完成后才能进入会话门禁。相同操作号不可跨代次复用。
        request.extend(generation.to_le_bytes());
        let sub = (self.subscription)(player, pos).context("scene subscription revoked")?;
        request.extend(sub.to_le_bytes());
        let digest = mw_session::digest(&request);
        let outcome = {
            let mut sessions = self.sessions(player)?;
            let now = self.started.elapsed().as_millis() as u64;
            sessions.expire(player, now);
            if matches!(sessions.phase(player), Phase::Suspended { .. }) {
                sessions
                    .resume(player, generation, 0, now, 0)
                    .map_err(|_| anyhow!("resume denied"))?;
            } else {
                sessions.secure_verified(player);
                sessions
                    .authenticated(player, generation)
                    .map_err(|_| anyhow!("login denied"))?;
            }
            let outcome = sessions.submit(player, op, digest);
            sessions.disconnected(player, now);
            outcome
        };
        match outcome {
            Ok(Admit::New) => {}
            Ok(Admit::Replay(data)) => {
                // 回放仍逐字节核对原请求和代次。直接交给传输层，不重复读取发布源。
                ensure!(data.head() == request, "operation conflict");
                return Ok(self.replies.sending(data.body().clone(), true));
            }
            Ok(Admit::InFlight) => return Err(crate::RequestError::Busy.into()),
            Ok(Admit::Stale { .. }) => {
                self.replies.record_stale();
                return Err(crate::RequestError::ResyncRequired.into());
            }
            _ => bail!("operation rejected"),
        }
        // 读取已编码的只读快照不占用会话锁。失败没有副作用，可撤销在途标记。
        let publication = (self.source)(player, pos).filter(|p| p.pos() == pos);
        let Some(publication) = publication else {
            self.sessions(player)?.abort(player, op);
            bail!("scene not published");
        };
        let receipt = publication.reply(base);
        self.sessions(player)?
            .commit_shared(player, op, request, receipt.clone())
            .map_err(|_| anyhow!("receipt unavailable"))?;
        Ok(self.replies.sending(receipt, false))
    }
}

fn take<const N: usize>(input: &mut &[u8]) -> Result<[u8; N]> {
    let (bytes, rest) = input.split_at_checked(N).context("truncated scene")?;
    *input = rest;
    Ok(bytes.try_into()?)
}
