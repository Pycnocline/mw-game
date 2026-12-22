//! 选装畜牧宿主需要的生物读写：列出活动个体，生成指定种类的个体。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_runtime::{ActorDelta, Residency};

/// 一个活动个体：编号、种类名称、位置（毫米）。
pub(in crate::authority) type ActiveActor = (u64, String, [i32; 3]);

impl Wildlife {
    /// 全部活动个体，按编号有序。停放的个体不在内。
    #[cfg_attr(not(feature = "husbandry"), allow(dead_code))]
    pub(in crate::authority) fn active_actors(&self) -> Vec<ActiveActor> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter_map(|rec| Some((rec.id, names.name(rec.kind)?.to_owned(), rec.pose.pos_mm)))
            .collect()
    }

    /// 移除个体。
    #[cfg_attr(not(any(feature = "combat", feature = "husbandry")), allow(dead_code))]
    pub(in crate::authority) fn despawn(&mut self, id: u64) {
        self.run_actor_op(ActorOp::Despawn { id });
    }

    /// 在 `pos_mm` 生成一个常驻个体并发布给分区流，成功返回编号。
    #[cfg_attr(not(feature = "husbandry"), allow(dead_code))]
    pub(in crate::authority) fn spawn_kind(&mut self, kind: &str, pos_mm: [i32; 3]) -> Option<u64> {
        let op = ActorOp::SpawnWith {
            kind: kind.to_owned(),
            pos_mm,
            residency: Residency::Persistent,
        };
        self.run_actor_op(op).into_iter().find_map(|d| match d {
            ActorDelta::Spawned(rec) => Some(rec.id),
            _ => None,
        })
    }
}
