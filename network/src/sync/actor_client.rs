//! 客户端生物同步状态机，按本地 `"actor"` 名称表重映射远端句柄并支持撤销回滚。

use super::wire;
use anyhow::{bail, ensure, Result};
use mw_runtime::{Handle, NameTable};
use mw_wire::{
    decode_actor_deltas, decode_actor_table, open, ActorReplicator, ActorUndoLog, Kind,
    ReplicatedActor,
};

/// 客户端生物同步状态机，按本地 `"actor"` 名称表重映射远端句柄。
#[derive(Debug, Clone)]
pub struct ActorClient {
    replicator: ActorReplicator,
}

impl ActorClient {
    /// 使用本地 `"actor"` 名称表构建客户端同步状态。
    pub fn new(local_kinds: &NameTable) -> Self {
        Self {
            replicator: ActorReplicator::from_local_names(local_kinds.names()),
        }
    }

    /// 应用一帧 `Kind::ActorTable`。
    pub fn apply_table_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, payload) = wire(open(frame))?;
        ensure!(kind == Kind::ActorTable, "expected actor table frame");
        let update = wire(decode_actor_table(payload))?;
        self.replicator.apply_table(&update)?;
        Ok(())
    }

    /// 应用一帧 `Kind::ActorDelta`。
    pub fn apply_delta_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, payload) = wire(open(frame))?;
        ensure!(kind == Kind::ActorDelta, "expected actor delta frame");
        let batch = wire(decode_actor_deltas(
            payload,
            self.replicator.remote_table_len(),
        ))?;
        self.replicator.apply_batch(&batch)?;
        Ok(())
    }

    /// 按帧类型分发并应用一帧名称表或增量。
    pub fn apply_frame(&mut self, frame: &[u8]) -> Result<()> {
        let (_, kind, _) = wire(open(frame))?;
        match kind {
            Kind::ActorTable => self.apply_table_frame(frame),
            Kind::ActorDelta => self.apply_delta_frame(frame),
            other => bail!("unexpected actor sync frame {other:?}"),
        }
    }

    /// 读取远端已同步名称表长度。
    pub fn remote_table_len(&self) -> u32 {
        self.replicator.remote_table_len()
    }

    /// 读取已应用的最新修订号。
    pub fn revision(&self) -> u64 {
        self.replicator.revision()
    }

    /// 查询同步后的实体状态。
    pub fn get(&self, id: u64) -> Option<&ReplicatedActor> {
        self.replicator.get(id)
    }

    /// 返回实体映射后的本地种类句柄。
    pub fn local_handle(&self, id: u64) -> Option<Handle> {
        self.replicator.get(id).map(|a| Handle(a.kind_handle))
    }

    /// 当前活跃的同步实体数量。
    pub fn len(&self) -> usize {
        self.replicator.len()
    }

    /// 是否没有同步实体。
    pub fn is_empty(&self) -> bool {
        self.replicator.is_empty()
    }

    pub(super) fn apply_frame_logged(
        &mut self,
        frame: &[u8],
        log: &mut ActorUndoLog,
    ) -> Result<()> {
        let (_, kind, payload) = wire(open(frame))?;
        match kind {
            Kind::ActorTable => {
                let update = wire(decode_actor_table(payload))?;
                self.replicator.apply_table_logged(&update, log)?;
                Ok(())
            }
            Kind::ActorDelta => {
                let batch = wire(decode_actor_deltas(
                    payload,
                    self.replicator.remote_table_len(),
                ))?;
                self.replicator.apply_batch_logged(&batch, log)?;
                Ok(())
            }
            other => bail!("unexpected actor sync frame {other:?}"),
        }
    }

    pub(super) fn rollback(&mut self, log: &mut ActorUndoLog) {
        self.replicator.rollback(log);
    }
}
