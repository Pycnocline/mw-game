//! 没有目标时的敌怪：按 [`mw_behavior`] 闲逛，避开墙和悬崖。

use super::ai::AiOutput;
use super::data::{MOB_SPEC, MOB_WANDER_SPEED_MM_S};
use super::driver::CombatHost;
use super::ground::Ground;
use mw_behavior::{steer, wander, Heading, Stride, Wanderer};
use mw_runtime::ActorPose;

/// 直走不通时绕行一步；`step` 不是向前走时返回 `None`。
pub(super) fn detour(g: &dyn Ground, pose: &ActorPose, yaw: i32, step: i64) -> Option<ActorPose> {
    if step <= 0 {
        return None;
    }
    let stride = Stride {
        half_width_mm: MOB_SPEC.half_width_mm,
        length_mm: step,
        drop: 2,
    };
    let facing = Heading::from_yaw(pose.yaw_mdeg);
    let want = Heading::from_yaw(yaw);
    let (pos_mm, heading) = steer(&|p| g.cell(p), pose.pos_mm, facing, want, stride)?;
    Some(ActorPose {
        pos_mm,
        vel_mm_s: [0; 3],
        yaw_mdeg: heading.yaw_mdeg(),
    })
}

/// 此刻在世（未自爆）的敌怪，位姿取本轮已算出的最新值。
pub(super) fn live_poses(mobs: &[(u64, ActorPose)], out: &AiOutput) -> Vec<(u64, ActorPose)> {
    mobs.iter()
        .filter(|(o, _)| !out.bursts.iter().any(|b| b.mob == *o))
        .map(|&(o, p)| {
            let latest = out.poses.iter().rev().find(|(i, _)| *i == o);
            (o, latest.map_or(p, |&(_, q)| q))
        })
        .collect()
}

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
