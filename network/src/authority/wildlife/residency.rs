//! 野生生物宿主的区块活跃态查询与停放/唤醒操作。

use super::streams::runtime_chunk;
use super::{ActorOp, Wildlife};
use mw_world::ChunkPos;

impl Wildlife {
    /// 区块当前是否处于活跃装载集。
    pub(in crate::authority) fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.loaded.contains(&pos)
    }

    /// 当前所有处于活跃装载集的区块坐标（升序快照）。
    pub(in crate::authority) fn loaded_chunks(&self) -> Vec<ChunkPos> {
        self.loaded.iter().copied().collect()
    }

    /// 将已停放区块重新唤醒：插入活跃集并触发 `ActorOp::Unpark`。
    pub(in crate::authority) fn load(&mut self, pos: ChunkPos) {
        if self.loaded.insert(pos) {
            self.run_actor_op(ActorOp::Unpark {
                region: runtime_chunk(pos),
            });
        }
    }

    /// 将区块立即停放：移出活跃集、触发 `ActorOp::Park` 并卸载分区流。
    pub(in crate::authority) fn unload(&mut self, pos: ChunkPos) {
        self.loaded.remove(&pos);
        self.run_actor_op(ActorOp::Park {
            region: runtime_chunk(pos),
        });
        self.streams.unload(pos);
    }
}

#[cfg(test)]
/// 生物台账快照行：`(id, kind_index, pos_mm, vel_mm_s, yaw_mdeg)`。
pub(in crate::authority) type ActorLedgerRow = (u64, u32, [i32; 3], [i32; 3], i32);

#[cfg(test)]
impl Wildlife {
    /// 测试用：向生物域直接生成一只生物并同步到分区流。
    pub(in crate::authority) fn spawn_actor_for_test(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
    ) -> u64 {
        use mw_mod_actors::ActorsRead;
        let before: std::collections::BTreeSet<_> =
            self.actors.book().active().map(|a| a.id).collect();
        self.run_actor_op(ActorOp::Spawn {
            kind: kind.to_owned(),
            pos_mm,
        });
        self.actors
            .book()
            .active()
            .map(|a| a.id)
            .find(|id| !before.contains(id))
            .expect("spawned actor id")
    }

    /// 测试用：读取 `(活跃生物列表, 停放生物列表)` 的完整确定性快照。
    pub(in crate::authority) fn actor_ledger_for_test(
        &self,
    ) -> (Vec<ActorLedgerRow>, Vec<ActorLedgerRow>) {
        use mw_mod_actors::ActorsRead;
        let row = |a: &mw_runtime::ActorRecord| {
            (
                a.id,
                a.kind.0,
                a.pose.pos_mm,
                a.pose.vel_mm_s,
                a.pose.yaw_mdeg,
            )
        };
        let active: Vec<_> = self.actors.book().active().map(row).collect();
        let parked: Vec<_> = self.actors.book().parked().map(row).collect();
        (active, parked)
    }

    /// 测试用：读取当前生物分区流服务对指定区块的回复报文（经 `Wildlife::reply`）。
    pub(in crate::authority) fn stream_reply_for_test(
        &mut self,
        grants: &super::AuthorityGrants,
        ticket: [u8; 32],
        body: Vec<u8>,
    ) -> anyhow::Result<Vec<u8>> {
        self.reply(
            grants,
            super::Query {
                ticket,
                body,
                scope: None,
            },
        )
    }
}
