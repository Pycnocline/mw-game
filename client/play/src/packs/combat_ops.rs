//! 战斗玩法包的光照刷怪判定、精英词缀骰选、追击移动与伤害结算辅助。

use crate::packs::combat_data::{
    BASE_MOB_DAMAGE, BASE_MOB_HP, MAX_HOSTILE_MOBS, MOB_AGGRO_RADIUS_MM, MOB_ATTACK_COOLDOWN_MS,
    MOB_ATTACK_RADIUS_MM, MOB_CHASE_SPEED_MM_S, MOB_WANDERER_KIND, SPAWN_INTERVAL_MS,
};
use crate::packs::combat_save::MobState;
use crate::PackContext;
use mw_combat::{
    can_spawn_hostile, elite_roll, judge, pick_affixes, resolve, Elite, Fighter, NoArmor,
};
use mw_runtime::{ActorPose, Residency};
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;
use mw_world::{BlockAccess, BlockPos, World};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn effective_light(world: &World, env: &EnvironmentView, pos: BlockPos) -> u8 {
    let l = world.light(pos);
    l.sky.saturating_sub(env.sky_light_penalty).max(l.block)
}

pub(crate) fn roll_elite(seed: u64, spawn_idx: u64, dist_blocks: u32) -> Option<Elite> {
    let roll = judge(seed, &[spawn_idx, 1]);
    if !elite_roll(true, dist_blocks, roll) {
        return None;
    }
    let j_count = judge(seed, &[spawn_idx, 2]);
    let j1 = judge(seed, &[spawn_idx, 3]);
    let j2 = judge(seed, &[spawn_idx, 4]);
    Some(Elite {
        affixes: pick_affixes(j_count, j1, j2),
    })
}

pub(crate) fn default_mob_state(elite: Option<Elite>) -> MobState {
    let (max_hp, regen_per_s) = match &elite {
        Some(e) => (e.max_hp(BASE_MOB_HP), e.regen_per_s()),
        None => (BASE_MOB_HP, 0),
    };
    MobState {
        fighter: Fighter {
            hp: max_hp,
            max_hp,
            regen_per_s,
        },
        elite,
        last_attack_ms: 0,
    }
}

pub(crate) fn try_spawn_mob(
    mobs: &mut BTreeMap<u64, MobState>,
    spawn_counter: &mut u64,
    last_spawn_ms: &mut u64,
    ctx: &mut PackContext<'_>,
) {
    if ctx.now_ms < last_spawn_ms.saturating_add(SPAWN_INTERVAL_MS) {
        return;
    }
    let active_mobs = ctx
        .actors
        .active()
        .filter(|r| ctx.actors.kind_name(r.kind) == Some(MOB_WANDERER_KIND))
        .count();
    if active_mobs >= MAX_HOSTILE_MOBS {
        return;
    }
    let seed = ctx.seed as u64;
    let idx = *spawn_counter;
    let angle = judge(seed, &[idx, 10]) % 360;
    let rad = f32::from(angle as u16).to_radians();
    let dx = (rad.cos() * 10.0).round() as i32;
    let dz = (rad.sin() * 10.0).round() as i32;
    let feet = BlockPos::new(
        ctx.player_pos.x.floor() as i32 + dx,
        ctx.player_pos.y.floor() as i32,
        ctx.player_pos.z.floor() as i32 + dz,
    );
    if ctx.world.block(feet).is_none() {
        return;
    }
    if !can_spawn_hostile(effective_light(ctx.world, ctx.env, feet)) {
        return;
    }
    *last_spawn_ms = ctx.now_ms;
    *spawn_counter = spawn_counter.saturating_add(1);
    let dist = ((i64::from(feet.x).pow(2) + i64::from(feet.z).pow(2)) as f64).sqrt() as u32;
    let elite = roll_elite(seed, idx, dist);
    let residency = if elite.is_some() {
        Residency::Persistent
    } else {
        Residency::Ephemeral
    };
    let pos_mm = [feet.x * 1_000 + 500, feet.y * 1_000, feet.z * 1_000 + 500];
    if let Some(id) = ctx
        .actors
        .spawn_kind(MOB_WANDERER_KIND, pos_mm, Some(residency))
    {
        mobs.insert(id, default_mob_state(elite));
    }
}

pub(crate) fn step_mob_ai(
    mobs: &mut BTreeMap<u64, MobState>,
    dt_ms: u64,
    ctx: &mut PackContext<'_>,
) {
    let live_ids: BTreeSet<u64> = ctx
        .actors
        .active()
        .chain(ctx.actors.parked())
        .map(|r| r.id)
        .collect();
    mobs.retain(|id, _| live_ids.contains(id));

    let targets: Vec<(u64, ActorPose)> = ctx
        .actors
        .active()
        .filter(|r| ctx.actors.kind_name(r.kind) == Some(MOB_WANDERER_KIND))
        .map(|r| (r.id, r.pose))
        .collect();
    let px = (ctx.player_pos.x * 1_000.0) as i64;
    let pz = (ctx.player_pos.z * 1_000.0) as i64;
    for (id, pose) in targets {
        let mob = mobs.entry(id).or_insert_with(|| default_mob_state(None));
        let dx = px - i64::from(pose.pos_mm[0]);
        let dz = pz - i64::from(pose.pos_mm[2]);
        let dist_sq = dx * dx + dz * dz;
        if dist_sq > MOB_AGGRO_RADIUS_MM * MOB_AGGRO_RADIUS_MM {
            continue;
        }
        ctx.actors.set_next_turn_ms(id, u64::MAX);
        let dist = (dist_sq as f64).sqrt().max(1.0);
        if dt_ms > 0 && dist > 1_200.0 {
            let speed_pct = mob.elite.as_ref().map_or(100, Elite::speed_percent) as i64;
            let step = (MOB_CHASE_SPEED_MM_S * speed_pct / 100) * (dt_ms as i64) / 1_000;
            let move_x = (dx as f64 / dist * step as f64).round() as i32;
            let move_z = (dz as f64 / dist * step as f64).round() as i32;
            let yaw = ((dx as f64).atan2(dz as f64).to_degrees() * 1_000.0)
                .round()
                .rem_euclid(360_000.0) as i32;
            let next_pose = ActorPose {
                pos_mm: [
                    pose.pos_mm[0].saturating_add(move_x),
                    pose.pos_mm[1],
                    pose.pos_mm[2].saturating_add(move_z),
                ],
                vel_mm_s: [0; 3],
                yaw_mdeg: yaw,
            };
            ctx.actors.set_pose(id, next_pose);
        }
        if dist_sq <= MOB_ATTACK_RADIUS_MM * MOB_ATTACK_RADIUS_MM
            && ctx.now_ms >= mob.last_attack_ms.saturating_add(MOB_ATTACK_COOLDOWN_MS)
        {
            let dmg_pct = mob.elite.as_ref().map_or(100, Elite::damage_percent);
            let raw = (BASE_MOB_DAMAGE * dmg_pct / 100).max(1);
            let resolved = resolve(None, &NoArmor, raw, (1, 0), (0, 0), ctx.now_ms);
            ctx.damage_player(DamageSource::Mob(id as u32), resolved.taken);
            mob.last_attack_ms = ctx.now_ms;
        }
    }
}
