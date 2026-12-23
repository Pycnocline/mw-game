//! 临时敌怪远离消失与 64 格刷怪名额统计的单元测试。
use mw_runtime::coord;

use super::tests::{at, open_empty, Flat};
use super::*;
use mw_combat::{judge, JUDGE_RANGE};
use mw_runtime::{ActorPose, Residency};
use std::collections::BTreeSet;

fn cand(id: u64, x_mm: i32, y_mm: i32, z_mm: i32, residency: Residency) -> MobCandidate {
    MobCandidate {
        id,
        pose: ActorPose {
            pos_mm: [x_mm, y_mm, z_mm].map(coord),
            vel_mm_s: [0; 3],
            yaw_mdeg: 0,
        },
        residency,
    }
}

#[test]
fn constants_match_spec_and_have_no_modulo_bias() {
    assert_eq!(MOB_DESPAWN_IDLE_MM, 32_000);
    assert_eq!(MOB_CAP_RADIUS_MM, 64_000);
    assert_eq!(MOB_DESPAWN_FAR_MM, 128_000);
    assert_eq!(MOB_DESPAWN_DELAY_MS, 30_000);
    assert_eq!(MOB_DESPAWN_CHECK_MS, 1_000);
    assert_eq!(MOB_DESPAWN_CHANCE_DENOM, 40);
    assert_eq!(JUDGE_RANGE % MOB_DESPAWN_CHANCE_DENOM, 0);
}

#[test]
fn immediate_despawn_beyond_128_blocks_only_ephemeral() {
    let mut host = open_empty(7);
    let players = [[0, 0, 0]];
    // 1: 恰好 128 格（不立即移除）；2: 128.001 格（立即移除）；3: 竖直方向超 128 格（立即移除）；
    // 4: 超 128 格但常驻（豁免）。
    let mobs = [
        cand(1, 128_000, 0, 0, Residency::Ephemeral),
        cand(2, 128_001, 0, 0, Residency::Ephemeral),
        cand(3, 0, 128_001, 0, Residency::Ephemeral),
        cand(4, 200_000, 0, 0, Residency::Persistent),
    ];
    // 无玩家时不移除任何怪。
    assert!(host.step_despawn(0, &mobs, &[]).is_empty());
    let removed = host.step_despawn(1_000, &mobs, &players);
    assert_eq!(removed, vec![2, 3]);
    assert_eq!(host.despawn_elapsed_ms(1), Some(0));
    assert_eq!(host.despawn_elapsed_ms(4), None);
    assert_eq!(host.view().kills, 0);
}

#[test]
fn mid_range_waits_30s_then_rolls_deterministically_every_second() {
    let seed = 42;
    let mob_id = 17;
    let hit_sec = (0u64..500)
        .find(|&sec| judge(seed, &[mob_id, DESPAWN_ROLL_TAG, sec]) % 40 == 0)
        .expect("500 次掷骰内应命中");
    let mut host = open_empty(seed);
    let mobs = [cand(mob_id, 50_000, 0, 0, Residency::Ephemeral)];
    let players = [[0, 0, 0]];
    assert!(host.step_despawn(0, &mobs, &players).is_empty());
    // 前 30 秒（含整 30 秒）绝不移除。
    assert!(host.step_despawn(30_000, &mobs, &players).is_empty());
    assert_eq!(host.despawn_elapsed_ms(mob_id), Some(30_000));
    for sec in 0..hit_sec {
        let t = 30_000 + (sec + 1) * 1_000;
        assert!(
            host.step_despawn(t, &mobs, &players).is_empty(),
            "第 {sec} 次掷骰（t={t}）不应命中"
        );
    }
    let hit_t = 30_000 + (hit_sec + 1) * 1_000;
    assert_eq!(host.step_despawn(hit_t, &mobs, &players), vec![mob_id]);
    assert_eq!(host.despawn_elapsed_ms(mob_id), None);
    assert_eq!(host.view().kills, 0);
}

#[test]
fn reset_on_player_entering_32_hit_and_aggro_lock() {
    let players_far = [[0, 0, 0]];
    let mob = [cand(1, 50_000, 0, 0, Residency::Ephemeral)];

    // 1. 玩家进入 32 格以内清零。
    let mut h1 = open_empty(3);
    h1.step_despawn(0, &mob, &players_far);
    h1.step_despawn(29_000, &mob, &players_far);
    assert_eq!(h1.despawn_elapsed_ms(1), Some(29_000));
    h1.step_despawn(29_500, &mob, &[[18_000, 0, 0]]);
    assert_eq!(h1.despawn_elapsed_ms(1), None);
    h1.step_despawn(30_000, &mob, &players_far);
    assert_eq!(h1.despawn_elapsed_ms(1), Some(0));
    h1.step_despawn(59_999, &mob, &players_far);
    assert_eq!(h1.despawn_elapsed_ms(1), Some(29_999));

    // 2. 敌怪受击清零。
    let mut h2 = open_empty(3);
    h2.step_despawn(0, &mob, &players_far);
    h2.step_despawn(29_000, &mob, &players_far);
    assert_eq!(h2.hurt(29_000, 1, &at(50_000, 0), 1), Strike::Hit);
    assert_eq!(h2.despawn_elapsed_ms(1), None);

    // 3. 敌怪锁定追击目标清零。
    let mut h3 = open_empty(3);
    h3.step_despawn(0, &mob, &players_far);
    h3.step_despawn(29_000, &mob, &players_far);
    let target = [Target {
        key: 0,
        pos_mm: [45_000, 0],
        eye_y_mm: 6_620,
    }];
    let out = h3.step_ai(
        29_000,
        50,
        &[(1, at(50_000, 0))],
        &target,
        &Flat { light: 0 },
    );
    assert_eq!(out.frozen, vec![1]);
    assert_eq!(h3.despawn_elapsed_ms(1), None);
}

#[test]
fn persistent_elite_and_hound_are_exempt() {
    let mut host = open_empty(11);
    let players = [[0, 0, 0]];
    // 1: 常驻普通生物；2: 精英敌怪（即使候选标为临时也须豁免）；3: 工作犬。
    host.send(0, "adopt 2 base:mob_wanderer 200 5 0 20 20 0 0");
    host.send(0, "hound_add 3");
    let mobs = [
        cand(1, 200_000, 0, 0, Residency::Persistent),
        cand(2, 200_000, 0, 0, Residency::Ephemeral),
        cand(3, 200_000, 0, 0, Residency::Ephemeral),
    ];
    for t in [0, 30_000, 120_000] {
        assert!(host.step_despawn(t, &mobs, &players).is_empty());
    }
    // 清理已离场编号时同步删除计时表。
    let eph = [cand(9, 50_000, 0, 0, Residency::Ephemeral)];
    host.step_despawn(0, &eph, &players);
    host.step_despawn(5_000, &eph, &players);
    assert_eq!(host.despawn_elapsed_ms(9), Some(5_000));
    host.sync_gone(5_000, &BTreeSet::new());
    assert_eq!(host.despawn_elapsed_ms(9), None);
}

#[test]
fn cap_counts_only_within_64_blocks_3d() {
    let mobs = [
        (1, at(64_000, 0)),
        (2, at(64_001, 0)),
        (
            3,
            ActorPose {
                pos_mm: [0, 69_000, 0],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            },
        ),
        (
            4,
            ActorPose {
                pos_mm: [0, 69_001, 0],
                vel_mm_s: [0; 3],
                yaw_mdeg: 0,
            },
        ),
        // 三维距离 sqrt(40^2 + 50^2) = sqrt(4100) ≈ 64.03 > 64。
        (5, at(40_000, 50_000)),
        // 三维距离 sqrt(36^2 + 48^2) = 60 <= 64。
        (6, at(36_000, 48_000)),
    ];
    // `at()` 的脚高为 5_000 mm，以 `[0, 5_000, 0]` 为玩家脚底中心。
    assert_eq!(count_mobs_within_cap(&mobs, [0, 5_000, 0]), 3);
}

#[test]
fn step_rate_independence_20hz_60hz_and_non_uniform() {
    let seed = 42;
    let mob_id = 17;
    let mobs = [cand(mob_id, 50_000, 0, 0, Residency::Ephemeral)];
    let players = [[0, 0, 0]];
    let run = |steps: &[u64]| -> u64 {
        let mut host = open_empty(seed);
        let mut now = 0;
        assert!(host.step_despawn(0, &mobs, &players).is_empty());
        let mut idx = 0;
        loop {
            let dt = steps[idx % steps.len()];
            idx += 1;
            now += dt;
            if !host.step_despawn(now, &mobs, &players).is_empty() {
                return now;
            }
            assert!(now < 500_000, "应在 500 秒内命中");
        }
    };
    let expected = run(&[1_000]);
    let hz20 = run(&[50]);
    let hz60 = run(&[16, 17, 17]);
    let mixed = run(&[13, 87, 250, 650]);
    // 均在命中整秒区间内触发（误差不超过单步长度）。
    assert_eq!(hz20, expected);
    assert_eq!(hz60, expected);
    assert!((expected..expected + 1_000).contains(&mixed));
    assert_eq!((mixed - 30_000) / 1_000, (expected - 30_000) / 1_000);
}

#[test]
fn fork_copies_timer_and_save_open_clears_it() {
    let mut host = open_empty(5);
    let mobs = [cand(1, 50_000, 0, 0, Residency::Ephemeral)];
    let players = [[0, 0, 0]];
    host.step_despawn(0, &mobs, &players);
    host.step_despawn(15_000, &mobs, &players);
    let cloned = host.fork();
    assert_eq!(cloned.despawn_elapsed_ms(1), Some(15_000));
    let bytes = host.save();
    let (reopened, _) = CombatHost::open(5, 15_000, Some(&bytes), &super::tests::NoBook).unwrap();
    assert_eq!(reopened.despawn_elapsed_ms(1), None);
}
