//! 生物同步原地应用的撤销日志与回滚逻辑。

use crate::{
    ActorDeltaBatch, ActorKindTable, ActorReplicator, ActorSyncError, ReplicatedActor,
    WireActorDelta, WireError,
};

/// 生物同步原地应用时记录的单项逆操作，失败时按倒序回滚。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UndoOp {
    /// 将远端种类名称表回退到追加前长度 `prev_len`。
    TableTruncate {
        /// 追加前的远端名称表长度。
        prev_len: usize,
    },
    /// 撤销一次生成操作（删除对应实体）。
    RemoveSpawned {
        /// 待删除的实体编号。
        id: u64,
    },
    /// 撤销一次移动操作（恢复旧姿态）。
    RestorePose {
        /// 待恢复的实体编号。
        id: u64,
        /// 变更前位置（毫米）。
        pos_mm: [i32; 3],
        /// 变更前线速度（毫米/秒）。
        vel_mm_s: [i32; 3],
        /// 变更前偏航角（毫度）。
        yaw_mdeg: i32,
    },
    /// 撤销一次移除操作（插回原实体状态）。
    RestoreActor {
        /// 被移除前的完整实体状态。
        actor: ReplicatedActor,
    },
    /// 撤销一次修订号推进（恢复上一修订号）。
    RestoreRevision {
        /// 推进前的修订号。
        prev_rev: u64,
    },
}

/// 跨批次、跨帧原地应用时累积的撤销日志。
#[derive(Debug, Clone, Default)]
pub struct ActorUndoLog {
    ops: Vec<UndoOp>,
}

impl ActorUndoLog {
    /// 当前日志中记录的逆操作条数。
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    /// 日志是否为空。
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    pub(crate) fn push(&mut self, op: UndoOp) {
        self.ops.push(op);
    }

    pub(crate) fn pop_since(&mut self, mark: usize) -> Option<UndoOp> {
        if self.ops.len() > mark {
            self.ops.pop()
        } else {
            None
        }
    }
}

impl ActorReplicator {
    /// 原地应用一次远端种类名称表追加，并把回退操作记入撤销日志。
    pub fn apply_table_logged(
        &mut self,
        update: &ActorKindTable,
        log: &mut ActorUndoLog,
    ) -> Result<(), ActorSyncError> {
        let prev_len = self.remote_names.len();
        self.apply_table(update)?;
        if !update.names.is_empty() {
            log.push(UndoOp::TableTruncate { prev_len });
        }
        Ok(())
    }

    /// 原地应用单条生物增量，并把对应的逆操作记入撤销日志。
    pub fn apply_delta_logged(
        &mut self,
        delta: &WireActorDelta,
        log: &mut ActorUndoLog,
    ) -> Result<(), ActorSyncError> {
        self.apply_delta_inner(delta, Some(log))
    }

    pub(crate) fn apply_delta_inner(
        &mut self,
        delta: &WireActorDelta,
        log: Option<&mut ActorUndoLog>,
    ) -> Result<(), ActorSyncError> {
        match *delta {
            WireActorDelta::Spawned {
                id,
                kind_slot,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                if self.actors.contains_key(&id) {
                    return Err(ActorSyncError::DuplicateActor(id));
                }
                let (name, kind_handle) = self.resolve_slot(kind_slot)?;
                self.actors.insert(
                    id,
                    ReplicatedActor {
                        id,
                        kind_name: name.to_owned(),
                        kind_handle,
                        pos_mm,
                        vel_mm_s,
                        yaw_mdeg,
                    },
                );
                if let Some(log) = log {
                    log.push(UndoOp::RemoveSpawned { id });
                }
            }
            WireActorDelta::Moved {
                id,
                pos_mm,
                vel_mm_s,
                yaw_mdeg,
            } => {
                let actor = self
                    .actors
                    .get_mut(&id)
                    .ok_or(ActorSyncError::UnknownActor(id))?;
                if let Some(log) = log {
                    log.push(UndoOp::RestorePose {
                        id,
                        pos_mm: actor.pos_mm,
                        vel_mm_s: actor.vel_mm_s,
                        yaw_mdeg: actor.yaw_mdeg,
                    });
                }
                actor.pos_mm = pos_mm;
                actor.vel_mm_s = vel_mm_s;
                actor.yaw_mdeg = yaw_mdeg;
            }
            WireActorDelta::Removed { id } => {
                let actor = self
                    .actors
                    .remove(&id)
                    .ok_or(ActorSyncError::UnknownActor(id))?;
                if let Some(log) = log {
                    log.push(UndoOp::RestoreActor { actor });
                }
            }
        }
        Ok(())
    }

    /// 原地应用一批带修订号的生物增量；失败时仅回滚本批操作，成功时保留逆操作供跨帧回滚。
    pub fn apply_batch_logged(
        &mut self,
        batch: &ActorDeltaBatch,
        log: &mut ActorUndoLog,
    ) -> Result<(), ActorSyncError> {
        if batch.base_rev != self.rev {
            return Err(ActorSyncError::RevisionGap {
                have: self.rev,
                base: batch.base_rev,
            });
        }
        if batch.new_rev <= batch.base_rev {
            return Err(WireError::BadRun.into());
        }
        let mark = log.len();
        for delta in &batch.deltas {
            if let Err(err) = self.apply_delta_logged(delta, log) {
                self.rollback_to(log, mark);
                return Err(err);
            }
        }
        let prev_rev = self.rev;
        self.rev = batch.new_rev;
        log.push(UndoOp::RestoreRevision { prev_rev });
        Ok(())
    }

    /// 倒序回滚撤销日志中的全部操作。
    pub fn rollback(&mut self, log: &mut ActorUndoLog) {
        self.rollback_to(log, 0);
    }

    /// 倒序回滚撤销日志，直至保留 `mark` 条早期操作。
    pub fn rollback_to(&mut self, log: &mut ActorUndoLog, mark: usize) {
        while let Some(op) = log.pop_since(mark) {
            match op {
                UndoOp::TableTruncate { prev_len } => {
                    for removed in self.remote_names.drain(prev_len..) {
                        self.remote_seen.remove(&removed);
                    }
                    self.to_local.truncate(prev_len);
                }
                UndoOp::RemoveSpawned { id } => {
                    self.actors.remove(&id);
                }
                UndoOp::RestorePose {
                    id,
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                } => {
                    if let Some(actor) = self.actors.get_mut(&id) {
                        actor.pos_mm = pos_mm;
                        actor.vel_mm_s = vel_mm_s;
                        actor.yaw_mdeg = yaw_mdeg;
                    }
                }
                UndoOp::RestoreActor { actor } => {
                    self.actors.insert(actor.id, actor);
                }
                UndoOp::RestoreRevision { prev_rev } => {
                    self.rev = prev_rev;
                }
            }
        }
    }
}
