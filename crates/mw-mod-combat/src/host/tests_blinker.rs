//! 瞬移幼体的测试：不追玩家、推开震荡者、受袭瞬移、落点要有立足处，期望值按规则手算。
use mw_runtime::Coord;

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

fn cell(p: &ActorPose) -> [Coord; 3] {
    p.pos_mm.map(|v| v.div_euclid(1_000))
}

#[test]
fn blinker_ignores_the_player_even_when_adjacent() {
    let mut host = open_empty(1);
    let p = at(500, 0);
    adopt(&mut host, 1, MOB_BLINKER_KIND, &p);
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    let out = host.step_ai(2_000, 1_000, &[(1, p)], &me, &Flat { light: 0 });
    // 中立：不伤人、不追、不自爆，也不暂停默认游走。
    assert!(out.hits.is_empty() && out.poses.is_empty() && out.frozen.is_empty());
    assert!(out.bursts.is_empty());
}

#[test]
fn blinker_pushes_a_close_shocker_away_without_damage_and_waits_out_the_cooldown() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let (b, s) = (at(1_000, 0), at(2_000, 0));
    adopt(&mut host, 1, MOB_BLINKER_KIND, &b);
    adopt(&mut host, 2, MOB_SHOCKER_KIND, &s);
    let out = host.step_ai(2_000, 1_000, &[(1, b), (2, s)], &[], &g);
    // 幼体在 (1,5,0)，震荡者在 (2,5,0)：方向 +x，推 2 格到 (4,5,0)，高度不变。
    assert_eq!(out.poses.len(), 1);
    assert_eq!(out.poses[0].0, 2);
    assert_eq!(out.poses[0].1.pos_mm, [4_500, 5_000, 500]);
    assert_eq!(host.view().enemies[&2].pos, [4, 5, 0]);
    assert_eq!(host.view().enemies[&2].fighter.hp, BASE_MOB_HP);
    assert_eq!(host.view().enemies[&1].last_attack_ms, 2_000);
    // 冷却 1 秒：1.5 秒时把震荡者放回触及圈也不推；3 秒时再推。
    let again = host.step_ai(2_500, 500, &[(1, b), (2, s)], &[], &g);
    assert!(again.poses.is_empty());
    let later = host.step_ai(3_000, 500, &[(1, b), (2, s)], &[], &g);
    assert_eq!(later.poses.len(), 1);
}

#[test]
fn blinker_leaves_other_mobs_alone() {
    let mut host = open_empty(1);
    let (b, z) = (at(1_000, 0), at(2_000, 0));
    adopt(&mut host, 1, MOB_BLINKER_KIND, &b);
    adopt(&mut host, 2, MOB_WANDERER_KIND, &z);
    let out = host.step_ai(2_000, 1_000, &[(1, b), (2, z)], &[], &Flat { light: 0 });
    assert!(out.poses.is_empty());
}

fn struck_rig(seed: u64) -> (CombatHost, ActorPose) {
    let mut host = open_empty(seed);
    let p = at(10_500, 10_500);
    adopt(&mut host, 1, MOB_BLINKER_KIND, &p);
    // 铁剑 7 点伤害，基础生命 10：没倒下。
    assert_eq!(host.strike(1_500, 1, &p, Some(IRON_SWORD)), Strike::Hit);
    (host, p)
}

#[test]
fn struck_blinker_blinks_one_to_four_cells_and_only_once() {
    let (mut host, p) = struck_rig(5);
    let out = host.step_ai(2_000, 1_000, &[(1, p)], &[], &Flat { light: 0 });
    assert_eq!(out.poses.len(), 1);
    let to = cell(&out.poses[0].1);
    assert!((1..=4).contains(&(to[0] - 10).abs()), "x {to:?}");
    assert!((1..=4).contains(&(to[2] - 10).abs()), "z {to:?}");
    assert_eq!(to[1], 5);
    assert_eq!(host.view().enemies[&1].pos, to);
    // 只瞬移一次：下一轮从新位置起不再动。
    let next = host.step_ai(
        3_000,
        1_000,
        &[(1, out.poses[0].1)],
        &[],
        &Flat { light: 0 },
    );
    assert!(next.poses.is_empty());
}

#[test]
fn blink_depends_on_the_strike_moment_not_on_when_it_is_settled() {
    let g = Flat { light: 0 };
    let (mut a, p) = struck_rig(5);
    let (mut b, _) = struck_rig(5);
    let oa = a.step_ai(2_000, 1_000, &[(1, p)], &[], &g);
    let ob = b.step_ai(1_550, 50, &[(1, p)], &[], &g);
    assert_eq!(oa.poses, ob.poses);
}

/// 只有原点这一格有地面：任何瞬移落点都没有立足处。
struct Pillar;

impl Ground for Pillar {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 5 && p[0] == 0 && p[2] == 0,
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn blink_needs_a_foothold_at_the_destination() {
    let mut host = open_empty(5);
    let p = at(500, 500);
    adopt(&mut host, 1, MOB_BLINKER_KIND, &p);
    assert_eq!(host.strike(1_500, 1, &p, Some(IRON_SWORD)), Strike::Hit);
    let out = host.step_ai(2_000, 1_000, &[(1, p)], &[], &Pillar);
    assert!(out.poses.is_empty());
    assert_eq!(host.view().enemies[&1].pos, [0, 5, 0]);
}

#[test]
fn killing_a_blinker_drops_nothing() {
    let mut host = open_empty(1);
    let p = at(2_000, 0);
    adopt(&mut host, 1, MOB_BLINKER_KIND, &p);
    host.strike(0, 1, &p, Some(IRON_SWORD));
    assert_eq!(
        host.strike(0, 1, &p, Some(IRON_SWORD)),
        Strike::Killed {
            loot: 0,
            powder: 0,
            affixes: 0
        }
    );
}
