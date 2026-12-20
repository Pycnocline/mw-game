//! 可选的生物视野。只保留最新不可变快照，慢帧不会在事件队列中堆积整个镜像。

use crate::{NetSession, WorkerMsg};
use mw_world::ChunkPos;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub use mw_network::sync::{
    ActorNameTable, PartStatus as ActorStatus, PartTracked as TrackedActor,
};

/// 客户端按视野轮询时单批区块数上限。服务端可以配置更小的值。
pub const MAX_ACTOR_CHUNKS: usize = 64;

/// 一个玩家当前可见的生物。快照没有收齐时仍展示已安装的版本。
#[derive(Clone, Debug, Default)]
pub struct ActorSnapshot {
    /// 按实体编号排列。`kind_slot` 已映射为本地名称表中的句柄。
    /// 名称表尚未到齐或本地缺少相应种类时，暂不展示该实体。
    pub actors: Vec<(u64, TrackedActor)>,
    /// 每个已查询区块当前的进度。`Partial` 也包含需要从头取快照的区块。
    pub chunks: BTreeMap<ChunkPos, ActorStatus>,
    /// 仅限生物同步的故障。自动重试成功后清除，不改变主会话的连接状态。
    pub error: Option<String>,
}

#[derive(Default, Clone)]
pub(crate) struct ActorFeed(Arc<Mutex<Option<Arc<ActorSnapshot>>>>);

impl ActorFeed {
    pub(crate) fn latest(&self) -> Option<Arc<ActorSnapshot>> {
        self.0.lock().ok()?.clone()
    }

    pub(crate) fn publish(&self, next: Option<ActorSnapshot>) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = next.map(Arc::new);
        }
    }
}

impl NetSession {
    /// 显式启用生物同步。默认关闭，再次启用会重建镜像。
    /// 生物视野独立于地形加载列表，实际授权范围只由服务端决定。
    /// `max_chunks` 必须在 1..=64 内，并且不超过服务端的单批限制。
    /// `local_kinds` 按本地句柄排列，重连后继续按名称匹配新会话的种类表。
    pub fn enable_actor_sync(
        &self,
        max_chunks: usize,
        local_kinds: ActorNameTable,
        chunks: Vec<ChunkPos>,
    ) -> Result<(), &'static str> {
        if !(1..=MAX_ACTOR_CHUNKS).contains(&max_chunks) {
            return Err("invalid actor chunk limit");
        }
        self.cmd_tx
            .send(WorkerMsg::EnableActors(
                max_chunks,
                local_kinds,
                chunks,
                self.actors.clone(),
            ))
            .map_err(|_| "session disconnected")
    }

    /// 替换生物视野。后台自动去重、分批和续页；传入空列表离开全部区块。
    pub fn set_actor_chunks(&self, chunks: Vec<ChunkPos>) {
        let _ = self.cmd_tx.send(WorkerMsg::SetActorChunks(chunks));
    }

    /// 关闭生物同步，丢弃已安装的镜像和未收齐的快照。
    pub fn disable_actor_sync(&self) {
        let _ = self.cmd_tx.send(WorkerMsg::DisableActors);
    }

    /// 读取后台最新快照，不消耗常规会话事件。关闭时为 None，重复读取共享同一份数据。
    pub fn poll_actors(&self) -> Option<Arc<ActorSnapshot>> {
        self.actors.latest()
    }
}
