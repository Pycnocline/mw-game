//! 震荡者自爆的测试：触及圈、半径、位移范围与不伤人，期望值按规则手算。

use super::tests::{at, open_empty, Flat};
use super::*;
use mw_runtime::ActorPose;

fn adopt(host: &mut CombatHost, id: u64, kind: &str, pose: &ActorPose) {
    let [x, y, z] = pose.pos_mm.map(|v| v.div_euclid(1_000));
    host.send(
        0,
        &format!("adopt {id} {kind} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 -"),
    );
}

fn me() -> [Target; 1] {
    [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }]
}

/// 震荡者在 1 格外（触及圈 1.8 格内）；2 号在炸点东侧 2 格，3 号在 8 格外。
fn rig(seed: u64) -> (CombatHost, Vec<(u64, ActorPose)>) {
    let mut host = open_empty(seed);
    let mobs = vec![(1, at(1_000, 0)), (2, at(3_500, 0)), (3, at(9_000, 0))];
    adopt(&mut host, 1, MOB_SHOCKER_KIND, &mobs[0].1);
    adopt(&mut host, 2, MOB_WANDERER_KIND, &mobs[1].1);
    adopt(&mut host, 3, MOB_WANDERER_KIND, &mobs[2].1);
    (host, mobs)
}

#[test]
fn shocker_bursts_on_contact_scattering_nearby_mobs_without_hurting_anyone() {
    let (mut host, mobs) = rig(1);
    let g = Flat { light: 0 };
    let out = host.step_ai(2_000, 1_000, &mobs, &me(), &g);
    // 不伤玩家；震荡者消失；炸点是它所在格 (1,5,0)。
    assert!(out.hits.iter().all(|h| h.mob != 1));
    assert_eq!(out.bursts.len(), 1);
    assert_eq!((out.bursts[0].mob, out.bursts[0].at), (1, [1, 5, 0]));
    assert!(!host.view().enemies.contains_key(&1));
    // 2 号在半径 4 格内（距炸点 2 格）：水平每轴挪 1 至 3 格，高度不变；震开后它从新位置起算追击。
    let moved = out.bursts[0].moved.clone();
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].0, 2);
    let to = moved[0].1.pos_mm.map(|v| v.div_euclid(1_000));
    assert!((1..=3).contains(&(to[0] - 3).abs()), "x 位移 {to:?}");
    assert!((1..=3).contains(&to[2].abs()), "z 位移 {to:?}");
    assert_eq!(to[1], 5);
    // 战斗状态里的位置与落实的位姿一致；8 格外的 3 号原地不动。
    assert_eq!(host.view().enemies[&2].pos, to);
    assert_eq!(host.view().enemies[&3].pos, [9, 5, 0]);
}

#[test]
fn burst_is_the_same_for_the_same_seed_and_moment() {
    let g = Flat { light: 0 };
    let (mut a, mobs) = rig(7);
    let (mut b, _) = rig(7);
    let oa = a.step_ai(2_000, 1_000, &mobs, &me(), &g);
    let ob = b.step_ai(2_000, 1_000, &mobs, &me(), &g);
    assert_eq!(oa.bursts, ob.bursts);
}

#[test]
fn shocker_out_of_reach_only_chases() {
    let mut host = open_empty(1);
    let far = at(3_000, 0);
    adopt(&mut host, 1, MOB_SHOCKER_KIND, &far);
    let out = host.step_ai(2_000, 1_000, &[(1, far)], &me(), &Flat { light: 0 });
    // 3 格外：不自爆，朝玩家走一秒 2200 毫米。
    assert!(out.bursts.is_empty());
    assert_eq!(out.poses[0].1.pos_mm, [800, 5_000, 0]);
    assert!(host.view().enemies.contains_key(&1));
}

#[test]
fn killing_a_shocker_drops_powder_but_a_zombie_does_not() {
    let mut host = open_empty(1);
    let p = at(2_000, 0);
    adopt(&mut host, 1, MOB_SHOCKER_KIND, &p);
    adopt(&mut host, 2, MOB_WANDERER_KIND, &p);
    // 基础生命 10，铁剑 7 伤害，两下击倒。
    assert_eq!(host.strike(0, 1, &p, Some(IRON_SWORD)), Strike::Hit);
    assert_eq!(
        host.strike(0, 1, &p, Some(IRON_SWORD)),
        Strike::Killed {
            loot: 1,
            powder: 1,
            affixes: 0
        }
    );
    host.strike(0, 2, &p, Some(IRON_SWORD));
    assert_eq!(
        host.strike(0, 2, &p, Some(IRON_SWORD)),
        Strike::Killed {
            loot: 1,
            powder: 0,
            affixes: 0
        }
    );
}

#[test]
fn elite_kill_reports_affix_count_and_double_loot() {
    let mut host = open_empty(1);
    let p = at(2_000, 0);
    let [x, y, z] = p.pos_mm.map(|v| v.div_euclid(1_000));
    // 词缀码 1、2（轻快、沉重）：生命不翻倍，仍是 10；铁剑 7 伤害，两下击倒。
    host.send(
        0,
        &format!("adopt 7 {MOB_WANDERER_KIND} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 1,2"),
    );
    assert_eq!(host.strike(0, 7, &p, Some(IRON_SWORD)), Strike::Hit);
    assert_eq!(
        host.strike(0, 7, &p, Some(IRON_SWORD)),
        Strike::Killed {
            loot: 2,
            powder: 0,
            affixes: 2
        }
    );
}
