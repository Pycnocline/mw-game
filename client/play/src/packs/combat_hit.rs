//! 战斗包的击杀掉落与爆炸击退接线，拆分自 `combat.rs` 以控制单文件规模。

use crate::pack_ctx::{PackContext, PackEvent};
use crate::packs::combat_data::{BONE_ITEM, MOB_KINDS, SHOCK_POWDER_ITEM};
use mw_mod_combat::host::{CombatHost, Strike};
use mw_runtime::ActorPose;
use mw_world::BlockPos;

/// 敌怪倒下时移除个体并留下战利品与精英奖励事件。
pub(super) fn finish_kill(
    actor_id: u64,
    pose: &ActorPose,
    loot: u32,
    powder: u32,
    affixes: u32,
    ctx: &mut PackContext<'_>,
) {
    ctx.actors.remove(actor_id);
    let drop_pos = BlockPos::new(
        pose.pos_mm[0].div_euclid(1_000),
        pose.pos_mm[1].div_euclid(1_000),
        pose.pos_mm[2].div_euclid(1_000),
    );
    let _ = ctx.drop_by_key(drop_pos, BONE_ITEM, loot);
    let _ = ctx.drop_by_key(drop_pos, SHOCK_POWDER_ITEM, powder);
    if affixes > 0 {
        ctx.emit(PackEvent::EliteKilled {
            actor_id,
            affixes,
            pos: drop_pos,
            dist: mw_mod_economy::host::horizontal_blocks(pose.pos_mm.map(i64::from)),
        });
    }
}

/// 处理敌怪受到爆炸冲击波：伤害大于零时扣血，未击倒且有推力时写入击退速度。
pub(super) fn handle_blasted(
    host: &mut CombatHost,
    actor_id: u64,
    damage: u32,
    push: [i32; 3],
    force: u16,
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
            finish_kill(actor_id, &rec.pose, loot, powder, affixes, ctx);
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
