//! 战斗玩法包的光照刷怪判定、精英词缀骰选、追击移动与伤害结算辅助。

use crate::packs::combat_data::{
    BASE_MOB_DAMAGE, BASE_MOB_HP, MAX_HOSTILE_MOBS, MOB_AGGRO_RADIUS_MM, MOB_ATTACK_COOLDOWN_MS,
    MOB_ATTACK_RADIUS_MM, MOB_CHASE_SPEED_MM_S, MOB_WANDERER_KIND, SPAWN_INTERVAL_MS,
};
use crate::PackContext;
use mw_combat::{can_spawn_hostile, elite_roll, judge, pick_affixes, resolve, Elite, NoArmor};
use mw_mod_combat::CombatSystem;
use mw_runtime::System;
use mw_runtime::{ActorPose, Residency};
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Registry, World};
use std::collections::BTreeSet;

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

/// 把一只没有战斗记录的生物按默认状态（基础生命、无词缀）登记进系统。
pub(crate) fn adopt_default(sys: &mut CombatSystem, id: u64, pose: &ActorPose, now_ms: u64) {
    let [x, y, z] = pose.pos_mm.map(|v| v.div_euclid(1_000));
    let cmd = format!("adopt {id} {MOB_WANDERER_KIND} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 -");
    if let Err(e) = sys.command(now_ms, cmd.as_bytes()) {
        eprintln!("combat system could not register mob {id}: {e}");
    }
}

fn passable(world: &World, reg: &Registry, p: BlockPos) -> bool {
    world
        .block(p)
        .is_some_and(|b| !reg.is_solid(b) && !reg.is_liquid(b))
}

/// 在 `x`、`z` 这一列里，从 `top_y` 往下找最多 `depth` 格，返回第一处可站立的脚位：
/// 脚下是固体且非液体，脚和头所在的两格都已加载且可通行。找不到（含未加载）返回 `None`。
pub(crate) fn standable_feet(
    world: &World,
    reg: &Registry,
    x: i32,
    z: i32,
    top_y: i32,
    depth: i32,
) -> Option<BlockPos> {
    (0..=depth).map(|d| top_y - d).find_map(|y| {
        let feet = BlockPos::new(x, y, z);
        let floor = world.block(BlockPos::new(x, y - 1, z))?;
        let ok = reg.is_solid(floor)
            && !reg.is_liquid(floor)
            && passable(world, reg, feet)
            && passable(world, reg, BlockPos::new(x, y + 1, z));
        ok.then_some(feet)
    })
}

pub(crate) fn try_spawn_mob(sys: &mut CombatSystem, ctx: &mut PackContext<'_>) {
    let (idx, last_spawn_ms) = (sys.view().spawn_counter, sys.view().last_spawn_ms);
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
    let angle = judge(seed, &[idx, 10]) % 360;
    let rad = f32::from(angle as u16).to_radians();
    let dx = (rad.cos() * 10.0).round() as i32;
    let dz = (rad.sin() * 10.0).round() as i32;
    let py = ctx.player_pos.y.floor() as i32;
    // 沿地表落点：玩家附近的地面高低不一，不能直接用玩家脚高，否则会刷进沙里或悬空。
    let Some(feet) = standable_feet(
        ctx.world,
        ctx.registry,
        ctx.player_pos.x.floor() as i32 + dx,
        ctx.player_pos.z.floor() as i32 + dz,
        py + 6,
        12,
    ) else {
        return;
    };
    if !can_spawn_hostile(effective_light(ctx.world, ctx.env, feet)) {
        return;
    }
    let dist = ((i64::from(feet.x).pow(2) + i64::from(feet.z).pow(2)) as f64).sqrt() as u32;
    let elite = roll_elite(seed, idx, dist);
    let residency = if elite.is_some() {
        Residency::Persistent
    } else {
        Residency::Ephemeral
    };
    let pos_mm = [feet.x * 1_000 + 500, feet.y * 1_000, feet.z * 1_000 + 500];
    let spawned = ctx
        .actors
        .spawn_kind(MOB_WANDERER_KIND, pos_mm, Some(residency));
    // 刷怪失败也消耗序号与时刻，与旧包一致。
    let cmd = match spawned {
        Some(id) => format!(
            "spawn_at {id} {MOB_WANDERER_KIND} {} {} {} {idx} {dist} {}",
            feet.x, feet.y, feet.z, ctx.now_ms
        ),
        None => format!("spawn_state {} {}", idx.saturating_add(1), ctx.now_ms),
    };
    if let Err(e) = sys.command(ctx.now_ms, cmd.as_bytes()) {
        eprintln!("combat system rejected spawn: {e}");
    }
}

pub(crate) fn step_mob_ai(sys: &mut CombatSystem, dt_ms: u64, ctx: &mut PackContext<'_>) {
    let live_ids: BTreeSet<u64> = ctx
        .actors
        .active()
        .chain(ctx.actors.parked())
        .map(|r| r.id)
        .collect();
    let gone: Vec<u64> = sys
        .view()
        .enemies
        .keys()
        .filter(|id| !live_ids.contains(id))
        .copied()
        .collect();
    for id in gone {
        let _ = sys.command(ctx.now_ms, format!("despawn {id}").as_bytes());
    }

    let targets: Vec<(u64, ActorPose)> = ctx
        .actors
        .active()
        .filter(|r| ctx.actors.kind_name(r.kind) == Some(MOB_WANDERER_KIND))
        .map(|r| (r.id, r.pose))
        .collect();
    let px = (ctx.player_pos.x * 1_000.0) as i64;
    let pz = (ctx.player_pos.z * 1_000.0) as i64;
    for (id, pose) in targets {
        if !sys.view().enemies.contains_key(&id) {
            adopt_default(sys, id, &pose, ctx.now_ms);
        }
        let Some(mob) = sys.view().enemies.get(&id) else {
            continue;
        };
        let (elite, last_attack_ms) = (mob.elite.clone(), mob.last_attack_ms);
        let dx = px - i64::from(pose.pos_mm[0]);
        let dz = pz - i64::from(pose.pos_mm[2]);
        let dist_sq = dx * dx + dz * dz;
        if dist_sq > MOB_AGGRO_RADIUS_MM * MOB_AGGRO_RADIUS_MM {
            continue;
        }
        ctx.actors.set_next_turn_ms(id, u64::MAX);
        let dist = (dist_sq as f64).sqrt().max(1.0);
        'chase: {
            if dt_ms > 0 && dist > 1_200.0 {
                let speed_pct = elite.as_ref().map_or(100, Elite::speed_percent) as i64;
                let step = (MOB_CHASE_SPEED_MM_S * speed_pct / 100) * (dt_ms as i64) / 1_000;
                let move_x = (dx as f64 / dist * step as f64).round() as i32;
                let move_z = (dz as f64 / dist * step as f64).round() as i32;
                let yaw = ((dx as f64).atan2(dz as f64).to_degrees() * 1_000.0)
                    .round()
                    .rem_euclid(360_000.0) as i32;
                let nx = pose.pos_mm[0].saturating_add(move_x);
                let nz = pose.pos_mm[2].saturating_add(move_z);
                // 跟随地形：最多上一格、下两格；前方是墙或悬崖则原地转向不前进。
                let cur_y = pose.pos_mm[1].div_euclid(1_000);
                let Some(ground) = standable_feet(
                    ctx.world,
                    ctx.registry,
                    nx.div_euclid(1_000),
                    nz.div_euclid(1_000),
                    cur_y + 1,
                    3,
                ) else {
                    let turn = ActorPose {
                        yaw_mdeg: yaw,
                        ..pose
                    };
                    ctx.actors.set_pose(id, turn);
                    break 'chase;
                };
                let next_pose = ActorPose {
                    pos_mm: [nx, ground.y * 1_000, nz],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: yaw,
                };
                ctx.actors.set_pose(id, next_pose);
            }
        }
        if dist_sq <= MOB_ATTACK_RADIUS_MM * MOB_ATTACK_RADIUS_MM
            && ctx.now_ms >= last_attack_ms.saturating_add(MOB_ATTACK_COOLDOWN_MS)
        {
            let dmg_pct = elite.as_ref().map_or(100, Elite::damage_percent);
            let raw = (BASE_MOB_DAMAGE * dmg_pct / 100).max(1);
            let resolved = resolve(None, &NoArmor, raw, (1, 0), (0, 0), ctx.now_ms);
            ctx.damage_player(DamageSource::Mob(id as u32), resolved.taken);
            let _ = sys.command(
                ctx.now_ms,
                format!("attacked {id} {}", ctx.now_ms).as_bytes(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Chunk, ChunkPos, AIR};

    fn world_with_ground(top: i32) -> (World, Registry) {
        let mut reg = Registry::new();
        let sand = reg.register(BlockDef::solid("test:sand", 1)).unwrap();
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        for x in 0..8 {
            for z in 0..8 {
                for y in 0..=top {
                    w.set_block(BlockPos::new(x, y, z), sand);
                }
            }
        }
        (w, reg)
    }

    #[test]
    fn spawn_lands_on_top_of_the_ground_not_inside_it() {
        let (w, reg) = world_with_ground(5);
        // 从高于地面的位置往下找：落在最高固体之上。
        let feet = standable_feet(&w, &reg, 3, 3, 10, 12).unwrap();
        assert_eq!(feet, BlockPos::new(3, 6, 3));
        // 起点已经埋进沙里时，只会向下找，找不到可站立处（头顶被占）也不会刷在沙中。
        let buried = standable_feet(&w, &reg, 3, 3, 3, 2);
        assert!(buried.is_none());
    }

    #[test]
    fn unloaded_column_has_no_spawn_spot() {
        let (w, reg) = world_with_ground(5);
        assert!(standable_feet(&w, &reg, 100, 100, 10, 12).is_none());
    }
}
