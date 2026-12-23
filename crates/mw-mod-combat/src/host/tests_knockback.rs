//! 击退规则、抗性、靠墙防穿模、时间步长确定性、无敌帧与爆炸推力的宿主测试。
use mw_runtime::{coord, Coord};

use super::tests::{at, open_empty, Flat};
use super::*;
use mw_combat::{
    blast_impulse, melee_impulse, step_knockback_body, DEFAULT_WEAPON_KNOCKBACK, KNOCKBACK_STUN_MS,
    MELEE_INVULN_MS, PLAYER_ATTACK_COOLDOWN_MS,
};
use mw_runtime::ActorPose;

/// 地面 y < 5 实心，在 x = wall_x 处竖起一堵墙（y = 5..=12）。
struct WallAt {
    wall_x: i32,
}

impl Ground for WallAt {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 5 || (p[0] == coord(self.wall_x) && (5..=12).contains(&p[1])),
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn melee_impulse_direction_sprint_bonus_and_full_resistance() {
    let base = melee_impulse(
        [0, 5_000, 0],
        [3_000, 5_000, 4_000],
        DEFAULT_WEAPON_KNOCKBACK,
        false,
        0,
    );
    assert_eq!(base, [3_600, 2_770, 4_800]);
    let sprint = melee_impulse(
        [0, 5_000, 0],
        [3_000, 5_000, 4_000],
        DEFAULT_WEAPON_KNOCKBACK,
        true,
        0,
    );
    assert_eq!(sprint, [4_800, 2_770, 6_400]);
    let half = melee_impulse(
        [0, 5_000, 0],
        [2_000, 5_000, 0],
        DEFAULT_WEAPON_KNOCKBACK,
        false,
        500,
    );
    assert_eq!(half, [3_000, 1_385, 0]);
    let full = melee_impulse(
        [0, 5_000, 0],
        [2_000, 5_000, 0],
        DEFAULT_WEAPON_KNOCKBACK,
        true,
        1_000,
    );
    assert_eq!(full, [0, 0, 0]);
    let same_xz = melee_impulse(
        [1_000, 5_000, 1_000],
        [1_000, 5_000, 1_000],
        DEFAULT_WEAPON_KNOCKBACK,
        false,
        0,
    );
    assert_eq!(same_xz, [0, 2_770, 0]);
}

#[test]
fn knockback_data_table_and_larger_mob_resistance() {
    let table = mw_combat::MobTable::from_json(mw_combat::MOBS_JSON).unwrap();
    assert_eq!(table.knockback_resistance(MOB_WANDERER_KIND), 0);
    assert!(table.knockback_resistance("base:mob_lurker") > 0);
    assert!(table.knockback_resistance("base:mob_lurker_dash") > 0);
    let bad = mw_combat::MOBS_JSON.replace(
        "\"knockback_resistance_permille\": 250",
        "\"knockback_resistance_permille\": 1001",
    );
    assert!(bad.contains("1001"));
    assert!(mw_combat::MobTable::from_json(&bad).is_err());

    let mut host = open_empty(1);
    host.send(0, "adopt 9 base:mob_lurker 2 5 0 20 20 0 -");
    let (_, w_pose) = host.melee_strike(
        0,
        1,
        &at(2_000, 0),
        Some(WOODEN_SWORD),
        [0, 5_000, 0],
        false,
    );
    let (_, l_pose) = host.melee_strike(
        0,
        9,
        &at(2_000, 0),
        Some(WOODEN_SWORD),
        [0, 5_000, 0],
        false,
    );
    assert!(l_pose.unwrap().vel_mm_s[0] < w_pose.unwrap().vel_mm_s[0]);
}

#[test]
fn mob_against_wall_does_not_clip_through() {
    let wall = WallAt { wall_x: 4 };
    let mut host = open_empty(1);
    // 墙在 x = 4000..5000，生物半宽 350，紧贴墙面站位为 x = 3650。
    let start = at(3_650, 500);
    let (strike, pushed) =
        host.melee_strike(0, 1, &start, Some(IRON_SWORD), [1_000, 5_000, 500], true);
    assert_eq!(strike, Strike::Hit);
    let mut pose = pushed.expect("应获得击退速度");
    for step in 1..=20 {
        let out = host.step_knockback(step * 50, &[(1, pose)], &wall);
        if let Some((_, next)) = out.into_iter().next() {
            pose = next;
        }
        assert!(
            pose.pos_mm[0] + coord(MOB_SPEC.half_width_mm) <= 4_000,
            "步 {step} 穿墙: pos={:?}",
            pose.pos_mm
        );
    }
    assert_eq!(pose.pos_mm[0], 3_650);
    assert_eq!(pose.pos_mm[1], 5_000);
    assert_eq!(pose.vel_mm_s, [0, 0, 0]);
}

#[test]
fn full_knockback_resistance_stays_stationary() {
    let solid = |p: [Coord; 3]| Some(p[1] < 5);
    let impulse = melee_impulse(
        [0, 5_000, 0],
        [2_000, 5_000, 0],
        DEFAULT_WEAPON_KNOCKBACK,
        true,
        1_000,
    );
    let (pos, vel, grounded) =
        step_knockback_body([2_000, 5_000, 0], impulse, 350, 1_800, 50, solid);
    assert_eq!((pos, vel, grounded), ([2_000, 5_000, 0], [0, 0, 0], true));
    assert_eq!(blast_impulse([10, 0, 0], 60, 1_000), [0, 0, 0]);
}

fn run_knockback_schedule(deltas: &[u64]) -> ActorPose {
    let flat = Flat { light: 0 };
    let mut host = open_empty(7);
    let start = at(5_000, 5_000);
    let (strike, pushed) = host.melee_strike(
        0,
        1,
        &start,
        Some(WOODEN_SWORD),
        [3_000, 5_000, 5_000],
        false,
    );
    assert_eq!(strike, Strike::Hit);
    let mut pose = pushed.unwrap();
    let mut now = 0u64;
    for &dt in deltas {
        now += dt;
        let out = host.step_knockback(now, &[(1, pose)], &flat);
        if let Some((_, next)) = out.into_iter().next() {
            pose = next;
        }
    }
    pose
}

#[test]
fn knockback_is_deterministic_across_tick_rates_and_step_slicing() {
    let hz_20 = run_knockback_schedule(&[50; 20]);
    let mut sixty = Vec::with_capacity(60);
    for i in 0..60 {
        sixty.push(if i % 3 == 0 { 16 } else { 17 });
    }
    assert_eq!(sixty.iter().sum::<u64>(), 1_000);
    let hz_60 = run_knockback_schedule(&sixty);
    let one_shot = run_knockback_schedule(&[1_000]);
    let fifty_steps = run_knockback_schedule(&[20; 50]);
    assert_eq!(hz_20, hz_60);
    assert_eq!(hz_20, one_shot);
    assert_eq!(hz_20, fifty_steps);
    // 水平约 2–3 格（默认木剑推力 6 m/s、上抛 3.5 m/s）。
    let moved = hz_20.pos_mm[0] - 5_000;
    assert!((2_000..=3_000).contains(&moved), "位移 {moved} mm");
    assert_eq!(hz_20.pos_mm[1], 5_000);
    assert_eq!(hz_20.vel_mm_s, [0, 0, 0]);
}

#[test]
fn invuln_window_stun_pause_and_player_cooldown() {
    let flat = Flat { light: 0 };
    let mut host = open_empty(1);
    let start = at(5_000, 0);
    let (s1, p1) = host.melee_strike(
        1_000,
        1,
        &start,
        Some(WOODEN_SWORD),
        [3_000, 5_000, 0],
        false,
    );
    assert_eq!(s1, Strike::Hit);
    let pose = p1.unwrap();
    let hp_after_first = host.view().enemies[&1].fighter.hp;
    assert_eq!(hp_after_first, BASE_MOB_HP - WOODEN_SWORD_DAMAGE);
    // 400 ms 无敌窗口内不再受近战伤害、也不再被击退。
    let (s2, p2) = host.melee_strike(
        1_000 + MELEE_INVULN_MS - 1,
        1,
        &pose,
        Some(IRON_SWORD),
        [3_000, 5_000, 0],
        true,
    );
    assert_eq!((s2, p2), (Strike::Immune, None));
    assert_eq!(host.view().enemies[&1].fighter.hp, hp_after_first);
    // 硬直窗口（300 ms）内 AI 暂停主动移动，只执行击退。
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    assert!(host.is_knocked_back(1_000 + KNOCKBACK_STUN_MS - 1, 1));
    let out = host.step_ai(1_050, 50, &[(1, pose)], &me, &flat);
    assert_eq!(out.frozen, vec![1]);
    assert!(out.poses[0].1.pos_mm[0] > pose.pos_mm[0], "仍按击退方向飞");
    // 满 400 ms 后可以再次命中。
    let (s3, _) = host.melee_strike(
        1_000 + MELEE_INVULN_MS,
        1,
        &out.poses[0].1,
        Some(WOODEN_SWORD),
        [3_000, 5_000, 0],
        false,
    );
    assert_eq!(s3, Strike::Hit);
    // 玩家攻速冷却 400 ms。
    host.note_player_attack(2_000, 7);
    assert!(!host.player_can_attack(2_000 + PLAYER_ATTACK_COOLDOWN_MS - 1, 7));
    assert!(host.player_can_attack(2_000 + PLAYER_ATTACK_COOLDOWN_MS, 7));
    assert!(host.player_can_attack(2_000, 8), "其他玩家不受影响");
}

#[test]
fn blast_impulse_reuses_hit_push_and_moves_mob() {
    let flat = Flat { light: 0 };
    let mut host = open_empty(1);
    let start = at(5_000, 5_000);
    let pushed = host
        .apply_blast_impulse(100, 1, &start, [12, 0, 0], 48)
        .expect("爆炸应产生推力");
    assert!(pushed.vel_mm_s[0] > 0 && pushed.vel_mm_s[1] > 0);
    let mut pose = pushed;
    for step in 1..=30 {
        let out = host.step_knockback(100 + step * 50, &[(1, pose)], &flat);
        if let Some((_, next)) = out.into_iter().next() {
            pose = next;
        }
    }
    assert!(pose.pos_mm[0] > start.pos_mm[0] + 1_500);
    assert_eq!(pose.pos_mm[1], 5_000);
    assert_eq!(pose.vel_mm_s, [0, 0, 0]);
}
