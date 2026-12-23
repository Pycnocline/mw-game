//! 单机：脚下空了的生物按统一重力往下掉。船和在轨的矿车由载具自己管，正被骑着的也一样；
//! 脱了轨的矿车没有约束，一样下落。敌怪的下落与击退在战斗宿主里一起结算。

use crate::actor_glide::STEP_MS;
use crate::game::VoxelGame;
use crate::vehicles::motion::cart_at;
use mw_behavior::{fall, Cell};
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
        let sim = self.sim_range();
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
                let c = r.pose.chunk();
                if !sim.contains(mw_world::ChunkPos::new(c.x, c.y, c.z)) {
                    return false;
                }
                let kind = actors.kind_name(r.kind);
                let railed = || {
                    let at = r.pose.pos_mm.map(|v| v as f32 / 1_000.0);
                    cart_at(self, glam::Vec3::from(at).as_dvec3(), 0.0).is_some()
                };
                let other = kind.is_some_and(|k| {
                    k == BOAT_KIND || k.starts_with("base:mob_") || (k == CART_KIND && railed())
                });
                Some(r.id) != riding && !other
            })
            .filter_map(|r| {
                let mut next = r.pose;
                for _ in 0..steps {
                    let (pos_mm, vy) = fall(&cells, next.pos_mm, next.vel_mm_s[1], STEP_MS);
                    next.pos_mm = pos_mm;
                    next.vel_mm_s[1] = vy;
                }
                (next != r.pose).then_some((r.id, next))
            })
            .collect();
        for (id, pose) in fallen {
            self.dim.actors.glide_actor(id, pose);
        }
    }
}
