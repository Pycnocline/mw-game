//! 战斗包的击杀掉落延迟队列与爆炸击退接线，拆分自 `combat.rs` 以控制单文件规模。

use crate::pack_ctx::{PackContext, PackEvent};
use crate::packs::combat_data::{BONE_ITEM, MOB_KINDS, SHOCK_POWDER_ITEM};
use mw_mod_combat::host::{CombatHost, Strike};
use mw_runtime::ActorPose;
use mw_world::BlockPos;

/// 击杀后等待死亡动画结束再生成掉落物的延迟（游戏毫秒）。
pub(super) const DEATH_DROP_DELAY_MS: u64 = 1_000;

/// 击杀当时已确定数量、等待死亡动画播完后落地的战利品条目。
pub(super) struct PendingDrop {
    due_ms: u64,
    actor_id: u64,
    pos: BlockPos,
    bone: u32,
    powder: u32,
    affixes: u32,
    dist: u32,
}

/// 敌怪倒下时标记死亡并移除个体；战利品在击杀当时确定数量，延后 1.0 s 落地。
pub(super) fn finish_kill(
    actor_id: u64,
    pose: &ActorPose,
    loot: u32,
    powder: u32,
    affixes: u32,
    pending: &mut Vec<PendingDrop>,
    ctx: &mut PackContext<'_>,
) {
    ctx.actors.kill(actor_id);
    let pos = BlockPos::new(
        pose.pos_mm[0].div_euclid(1_000),
        pose.pos_mm[1].div_euclid(1_000),
        pose.pos_mm[2].div_euclid(1_000),
    );
    pending.push(PendingDrop {
        due_ms: ctx.now_ms.saturating_add(DEATH_DROP_DELAY_MS),
        actor_id,
        pos,
        bone: loot,
        powder,
        affixes,
        dist: mw_mod_economy::host::horizontal_blocks(pose.pos_mm.map(i64::from)),
    });
}

/// 释放到点的待生成战利品与精英奖励事件。
pub(super) fn flush_due_drops(pending: &mut Vec<PendingDrop>, ctx: &mut PackContext<'_>) {
    let mut ready = Vec::new();
    let mut idx = 0;
    while idx < pending.len() {
        if ctx.now_ms >= pending[idx].due_ms {
            ready.push(pending.swap_remove(idx));
        } else {
            idx += 1;
        }
    }
    for drop in ready {
        let _ = ctx.drop_by_key(drop.pos, BONE_ITEM, drop.bone);
        let _ = ctx.drop_by_key(drop.pos, SHOCK_POWDER_ITEM, drop.powder);
        if drop.affixes > 0 {
            ctx.emit(PackEvent::EliteKilled {
                actor_id: drop.actor_id,
                affixes: drop.affixes,
                pos: drop.pos,
                dist: drop.dist,
            });
        }
    }
}

/// 处理敌怪受到爆炸冲击波：伤害大于零时扣血，未击倒且有推力时写入击退速度。
pub(super) fn handle_blasted(
    host: &mut CombatHost,
    actor_id: u64,
    damage: u32,
    push: [i32; 3],
    force: u16,
    pending: &mut Vec<PendingDrop>,
    ctx: &mut PackContext<'_>,
) {
    let Some(rec) = ctx.actors.record(actor_id) else {
        return;
    };
    if !ctx
        .actors
        .kind_name(rec.kind)
        .is_some_and(|k| MOB_KINDS.contains(&k))
    {
        return;
    }
    let now = ctx.now_ms;
    if damage > 0 {
        ctx.actors.hurt(actor_id);
        if let Strike::Killed {
            loot,
            powder,
            affixes,
        } = host.hurt(now, actor_id, &rec.pose, damage)
        {
            finish_kill(actor_id, &rec.pose, loot, powder, affixes, pending, ctx);
            return;
        }
    }
    if force > 0 {
        if let Some(alive) = ctx.actors.record(actor_id) {
            if let Some(pose) = host.apply_blast_impulse(now, actor_id, &alive.pose, push, force) {
                ctx.actors.set_pose(actor_id, pose);
            }
        }
    }
}
