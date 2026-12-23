//! 单机：脚下空了的生物往下掉。船和矿车由载具自己管，正被骑着的也一样。

use crate::actor_glide::STEP_MS;
use crate::game::VoxelGame;
use mw_behavior::{fall, Cell, FALL_MM_PER_S};
use mw_runtime::local::Interval;
use mw_runtime::ActorPose;
use mw_transport::{BOAT_KIND, CART_KIND};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 一次推进最多补这么多步，停了很久之后不用从头掉起。
const MAX_STEPS: u64 = 20;

impl VoxelGame {
    /// 按 `time` 里跨过的步数让悬空的生物下落，只由游戏时间决定。
    pub(crate) fn drop_actors(&mut self, time: Interval) {
        let steps = (time.to / STEP_MS - time.from / STEP_MS).min(MAX_STEPS);
        if steps == 0 {
            return;
        }
        let riding = self.riding();
        let (world, registry) = (self.dim.streamer.world(), &self.registry);
        let cells = |p: [i32; 3]| {
            let b = world.block(BlockPos::new(p[0], p[1], p[2]))?;
            Some(Cell {
                solid: registry.is_solid(b),
                liquid: registry.is_liquid(b),
            })
        };
        let actors = &self.dim.actors;
        let fallen: Vec<(u64, ActorPose)> = actors
            .active_iter()
            .filter(|r| {
                let kind = actors.kind_name(r.kind);
                let knocked = r.pose.vel_mm_s[1] != 0
                    || (r.pose.vel_mm_s != [0; 3]
                        && kind.is_some_and(|k| k.starts_with("base:mob_")));
                Some(r.id) != riding && !knocked && !matches!(kind, Some(BOAT_KIND | CART_KIND))
            })
            .filter_map(|r| {
                let drop = FALL_MM_PER_S * (steps * STEP_MS) as i64 / 1_000;
                let pos_mm = fall(&cells, r.pose.pos_mm, drop);
                (pos_mm != r.pose.pos_mm).then_some((r.id, ActorPose { pos_mm, ..r.pose }))
            })
            .collect();
        for (id, pose) in fallen {
            self.dim.actors.glide_actor(id, pose);
        }
    }
}
