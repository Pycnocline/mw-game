//! 单机牲畜的自主行为：闲逛、受惊逃跑、跟着手里的饲料走。规则在 `mw_behavior`，这里读世界、写位姿。

use crate::actor_glide::STEP_MS;
use crate::pack_ctx::PackContext;
use mw_behavior::{graze, sense, Cell, Scare, Wanderer};
use mw_mod_husbandry::host::{walker, FODDER_ITEM, PEN_FENCE_BLOCK};
use mw_runtime::local::Interval;
use mw_runtime::ActorPose;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 一次推进最多补这么多步。
const MAX_STEPS: u64 = 20;

/// 牲畜行为里唯一要记的事：最近的惊吓。不进存档。
#[derive(Default)]
pub(super) struct Grazing {
    scares: Vec<Scare>,
}

impl Grazing {
    pub(super) fn scare(&mut self, at: [i32; 3], now_ms: u64) {
        self.scares.push(Scare::new(at, now_ms));
    }

    /// 走过 `time` 里跨过的步数。原有的直线游走在这里停掉。
    pub(super) fn step(&mut self, ctx: &mut PackContext<'_>, time: Interval) {
        let first = time.from / STEP_MS + 1;
        let last = (time.to / STEP_MS).min(first + MAX_STEPS - 1);
        let lure = (ctx.held_key() == Some(FODDER_ITEM)).then(|| {
            let p = ctx.player_pos;
            [p.x, p.y, p.z].map(|v| (v * 1_000.0) as i32)
        });
        for step in first..=last {
            let now = step * STEP_MS;
            self.scares.retain(|s| !s.over(now));
            self.walk(ctx, now, lure);
        }
    }

    fn walk(&self, ctx: &mut PackContext<'_>, now: u64, lure: Option<[i32; 3]>) {
        let (world, registry) = (&*ctx.world, ctx.registry);
        let cells = |p: [i32; 3]| {
            let b = world.block(BlockPos::new(p[0], p[1], p[2]))?;
            let fence = registry.def(b).is_some_and(|d| d.name == PEN_FENCE_BLOCK);
            Some(Cell {
                solid: registry.is_solid(b),
                liquid: registry.is_liquid(b) || fence,
            })
        };
        let seed = ctx.seed as u64;
        let sim = ctx.sim_range;
        let moves: Vec<(u64, ActorPose)> = ctx
            .actors
            .active()
            .filter_map(|r| {
                let c = r.pose.chunk();
                if sim.is_some_and(|range| !range.contains(mw_world::ChunkPos::new(c.x, c.y, c.z)))
                {
                    return None;
                }
                let kind = ctx.actors.kind_name(r.kind)?;
                let (half_width_mm, speed_mm_s) = walker(kind)?;
                let who = Wanderer {
                    seed,
                    id: r.id,
                    speed_mm_s,
                    half_width_mm,
                };
                let senses = sense(r.pose.pos_mm, now, &self.scares, lure.as_slice());
                let (pos_mm, yaw_mdeg) = graze(
                    who,
                    senses,
                    now,
                    STEP_MS,
                    r.pose.pos_mm,
                    r.pose.yaw_mdeg,
                    &cells,
                );
                let next = ActorPose {
                    pos_mm,
                    vel_mm_s: [0, r.pose.vel_mm_s[1], 0],
                    yaw_mdeg,
                };
                Some((r.id, next))
            })
            .collect();
        for (id, pose) in moves {
            ctx.actors.set_next_turn_ms(id, u64::MAX);
            if ctx.actors.record(id).is_some_and(|r| r.pose != pose) {
                ctx.actors.set_pose(id, pose);
            }
        }
    }
}
