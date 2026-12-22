//! 没有目标时的敌怪：按 [`mw_behavior`] 闲逛，避开墙和悬崖。

use super::ai::AiOutput;
use super::data::{MOB_SPEC, MOB_WANDER_SPEED_MM_S};
use super::driver::CombatHost;
use super::ground::Ground;
use mw_behavior::{wander, Wanderer};
use mw_runtime::ActorPose;

impl CombatHost {
    /// 敌怪 `id` 记作闲逛中；`dt_ms` 非零时走一步，结果写进 `out`。
    pub(super) fn stroll(
        &self,
        now_ms: u64,
        dt_ms: u64,
        id: u64,
        pose: &ActorPose,
        g: &dyn Ground,
        out: &mut AiOutput,
    ) {
        out.idle.push(id);
        if dt_ms == 0 {
            return;
        }
        let who = Wanderer {
            seed: self.seed(),
            id,
            speed_mm_s: MOB_WANDER_SPEED_MM_S,
            half_width_mm: MOB_SPEC.half_width_mm,
        };
        let (pos_mm, yaw_mdeg) = wander(who, now_ms, dt_ms, pose.pos_mm, pose.yaw_mdeg, &|p| {
            g.cell(p)
        });
        let next = ActorPose {
            pos_mm,
            vel_mm_s: [0; 3],
            yaw_mdeg,
        };
        if next != *pose {
            out.strolls.push((id, next));
        }
    }
}
