//! 战斗包单机侧的远离消失与 64 格刷怪名额适配。

use crate::PackContext;
use mw_mod_combat::host::{count_mobs_within_cap, CombatHost, MobCandidate, MOB_KINDS};
use mw_runtime::ActorPose;
use std::collections::BTreeSet;

/// 把玩家脚底坐标换成整数毫米（与服务端同一口径）。
pub(super) fn player_feet_mm(p: glam::Vec3) -> [i64; 3] {
    [
        (f64::from(p.x) * 1_000.0).round() as i64,
        (f64::from(p.y) * 1_000.0).round() as i64,
        (f64::from(p.z) * 1_000.0).round() as i64,
    ]
}

/// 统计玩家 64 格三维距离内的活跃敌怪数量。
pub(super) fn near_mob_count(mobs: &[(u64, ActorPose)], player_pos: glam::Vec3) -> usize {
    count_mobs_within_cap(mobs, player_feet_mm(player_pos))
}

/// 执行共享宿主远离消失判定；命中的临时敌怪直接从台账无掉落移除并清理战斗记录。
pub(super) fn despawn_far_mobs(host: &mut CombatHost, ctx: &mut PackContext<'_>) {
    let candidates: Vec<MobCandidate> = ctx
        .actors
        .active()
        .filter(|r| {
            ctx.actors
                .kind_name(r.kind)
                .is_some_and(|k| MOB_KINDS.contains(&k))
        })
        .map(|r| MobCandidate {
            id: r.id,
            pose: r.pose,
            residency: r.residency,
        })
        .collect();
    let far = host.step_despawn(ctx.now_ms, &candidates, &[player_feet_mm(ctx.player_pos)]);
    if far.is_empty() {
        return;
    }
    for id in far {
        ctx.actors.remove(id);
    }
    let live: BTreeSet<u64> = ctx
        .actors
        .active()
        .chain(ctx.actors.parked())
        .map(|r| r.id)
        .collect();
    host.sync_gone(ctx.now_ms, &live);
}
