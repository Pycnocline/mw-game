//! 选装玩法包（战斗）对生物台账的读写入口：按种类列出、生成、改位姿、暂停游走与移除。
//! 全部经生物域的 `Op` 提交，增量照常发布给分区流，在线客户端沿现有生物通道看到这些个体。

use super::Wildlife;
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_runtime::{ActorDelta, ActorPose, ActorRecord, Residency};
use std::collections::BTreeSet;

impl Wildlife {
    /// 台账里某个编号的记录（活跃或停放）。
    pub(in crate::authority) fn actor_record(&self, id: u64) -> Option<ActorRecord> {
        self.actors.book().get(id).copied()
    }

    /// 台账里某个编号是不是指定种类。
    pub(in crate::authority) fn is_kind(&self, id: u64, kind: &str) -> bool {
        let handle = self.actors.names().handle(kind);
        handle.is_some() && self.actor_record(id).map(|r| r.kind) == handle
    }

    /// 若干种类合在一起的活跃个体与位姿，按编号升序。
    pub(in crate::authority) fn active_of_any(&self, kinds: &[&str]) -> Vec<(u64, ActorPose)> {
        let mut out: Vec<_> = kinds.iter().flat_map(|k| self.active_of(k)).collect();
        out.sort_by_key(|&(id, _)| id);
        out
    }

    /// 若干种类合在一起的活跃个体完整记录（含留存策略），按编号升序。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn active_records_of_any(&self, kinds: &[&str]) -> Vec<ActorRecord> {
        let handles: BTreeSet<_> = kinds
            .iter()
            .filter_map(|k| self.actors.names().handle(k))
            .collect();
        let mut out: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| handles.contains(&r.kind))
            .copied()
            .collect();
        out.sort_by_key(|r| r.id);
        out
    }

    /// 指定种类的活跃个体与位姿，按编号升序。
    pub(in crate::authority) fn active_of(&self, kind: &str) -> Vec<(u64, ActorPose)> {
        let Some(handle) = self.actors.names().handle(kind) else {
            return Vec::new();
        };
        let mut out: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| r.kind == handle)
            .map(|r| (r.id, r.pose))
            .collect();
        out.sort_by_key(|&(id, _)| id);
        out
    }

    /// 活跃与停放的全部编号。
    pub(in crate::authority) fn live_ids(&self) -> BTreeSet<u64> {
        let book = self.actors.book();
        book.active().chain(book.parked()).map(|r| r.id).collect()
    }

    /// 生成一个指定留存策略的个体，返回新编号；种类未登记返回 `None`。
    pub(in crate::authority) fn spawn_with(
        &mut self,
        kind: &str,
        pos_mm: [i32; 3],
        residency: Residency,
    ) -> Option<u64> {
        let deltas = self.run_actor_op(ActorOp::SpawnWith {
            kind: kind.to_owned(),
            pos_mm,
            residency,
        });
        deltas.iter().find_map(|d| match d {
            ActorDelta::Spawned(r) => Some(r.id),
            _ => None,
        })
    }

    /// 直接设定活跃个体的位姿。
    pub(in crate::authority) fn set_pose(&mut self, id: u64, pose: ActorPose) {
        self.run_actor_op(ActorOp::SetPose { id, pose });
    }

    /// 暂停被动游走，移动由玩法包接管。
    pub(in crate::authority) fn freeze(&mut self, id: u64) {
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
    }
}
