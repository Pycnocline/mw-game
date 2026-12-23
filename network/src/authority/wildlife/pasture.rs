//! 选装畜牧宿主需要的生物读写：列出活动个体，生成指定种类的个体。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_runtime::{ActorDelta, ActorPose, Residency};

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

    /// 让 `walk` 接手一批个体的走动：它返回新脚位和朝向的个体按此摆放，原有的直线游走停掉。
    /// 被骑着的不在其列。
    #[cfg_attr(not(feature = "husbandry"), allow(dead_code))]
    pub(in crate::authority) fn drive(
        &mut self,
        mut walk: impl FnMut(u64, &str, [i32; 3], i32) -> Option<([i32; 3], i32)>,
    ) {
        let names = self.actors.names();
        let moves: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| !self.riders.values().any(|&id| id == r.id))
            .filter_map(|r| {
                let kind = names.name(r.kind)?;
                let (pos_mm, yaw_mdeg) = walk(r.id, kind, r.pose.pos_mm, r.pose.yaw_mdeg)?;
                let next = ActorPose {
                    pos_mm,
                    vel_mm_s: [0, r.pose.vel_mm_s[1], 0],
                    yaw_mdeg,
                };
                Some((r.id, r.next_turn_ms, r.pose, next))
            })
            .collect();
        for (id, next_turn_ms, was, pose) in moves {
            if next_turn_ms != u64::MAX {
                self.run_actor_op(ActorOp::SetNextTurn {
                    id,
                    next_turn_ms: u64::MAX,
                });
            }
            if was != pose {
                self.run_actor_op(ActorOp::SetPose { id, pose });
            }
        }
    }

    /// 移除个体（卸载/普通销毁，不记入近期击杀）。
    #[cfg_attr(not(any(feature = "combat", feature = "husbandry")), allow(dead_code))]
    pub(in crate::authority) fn despawn(&mut self, id: u64) {
        self.hurt_seqs.remove(&id);
        self.run_actor_op(ActorOp::Despawn { id });
    }

    /// 击杀并移除个体，写入近期击杀表以区分死亡与卸载。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn kill(&mut self, id: u64) {
        if let Some(rec) = self.actors.book().get(id) {
            self.deaths.record(id, super::wire::chunk(rec.pose.pos_mm));
        }
        self.despawn(id);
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
