//! 敌怪分种的测试：近战僵尸类与远程骷髅类的距离、射程与冷却，期望值按规则手算。
use mw_runtime::Coord;

use super::tests::{at, open_empty, Flat};
use super::*;
use super::{line_clear, Cell, Ground};
use mw_runtime::ActorPose;
use std::collections::BTreeSet;

/// 登记一只远程骷髅类敌怪（编号 id，位置取自 pose）。
fn adopt_archer(host: &mut CombatHost, id: u64, pose: &ActorPose) {
    let [x, y, z] = pose.pos_mm.map(|v| v.div_euclid(1_000));
    host.send(
        0,
        &format!("adopt {id} {MOB_ARCHER_KIND} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 -"),
    );
}

#[test]
fn archer_keeps_its_distance_and_shoots_from_range_on_its_own_cooldown() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    // 10 格外：超出射程，朝玩家走一秒 2200 毫米，不出手。
    let (far, mid, near) = (at(10_000, 0), at(6_500, 0), at(3_000, 0));
    for (id, p) in [(1, &far), (2, &mid), (3, &near)] {
        adopt_archer(&mut host, id, p);
    }
    let out = host.step_ai(2_000, 1_000, &[(1, far)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [7_800, 5_000, 0]);
    assert!(out.hits.is_empty());
    // 6.5 格：在 5 到 8 格的舒适带内，原地不动，但够得着，直接射击，伤害与近战一致。
    let out = host.step_ai(2_000, 1_000, &[(2, mid)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [6_500, 5_000, 0]);
    assert_eq!(
        out.hits,
        vec![MobHit {
            mob: 2,
            player: 3,
            damage: 2
        }]
    );
    // 冷却 2 秒：1999 毫秒后不再射，满 2 秒再射。
    assert!(host.step_ai(3_999, 0, &[(2, mid)], &me, &g).hits.is_empty());
    assert_eq!(host.step_ai(4_000, 0, &[(2, mid)], &me, &g).hits.len(), 1);
    // 3 格：太近，后退一秒 2200 毫米拉开到 5200，同时仍然射击。
    let out = host.step_ai(2_000, 1_000, &[(3, near)], &me, &g);
    assert_eq!(out.poses[0].1.pos_mm, [5_200, 5_000, 0]);
    assert_eq!(out.hits.len(), 1);
}

#[test]
fn zombie_has_no_ranged_attack_and_spawns_include_every_kind() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    // 同样 6.5 格，近战僵尸在走近而不是射击。
    let out = host.step_ai(2_000, 1_000, &[(2, at(6_500, 0))], &me, &g);
    assert!(out.hits.is_empty());
    assert_eq!(out.poses[0].1.pos_mm, [4_300, 5_000, 0]);

    let mut kinds = BTreeSet::new();
    for i in 0..200u64 {
        let now = 5_000 * (i + 1);
        let plan = host
            .plan_spawn(now, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
            .unwrap();
        kinds.insert(plan.kind);
        host.finish_spawn(&plan, Some(100 + i), now);
        assert_eq!(host.view().enemies[&(100 + i)].kind, plan.kind);
        host.send(now, &format!("despawn {}", 100 + i));
    }
    assert_eq!(
        kinds,
        BTreeSet::from([
            MOB_WANDERER_KIND,
            MOB_ARCHER_KIND,
            MOB_SHOCKER_KIND,
            MOB_BLINKER_KIND
        ])
    );
}

/// 地面在 y < 5 实心，另有一堵墙：x 在 3 格（3000..4000 毫米）、y 5 到 12，一直延伸。
struct Walled;

impl Ground for Walled {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 5 || (p[0] == 3 && (5..=12).contains(&p[1])),
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn archer_cannot_shoot_through_a_wall_but_walks_toward_the_player() {
    let mut host = open_empty(1);
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    let mid = at(6_500, 0);
    adopt_archer(&mut host, 2, &mid);
    // 墙在 3 到 4 格之间，怪在 6.5 格：本在舒适带，可被挡住就不射，还会往前走一秒 2200 毫米找视线。
    let out = host.step_ai(2_000, 1_000, &[(2, mid)], &me, &Walled);
    assert!(out.hits.is_empty());
    assert_eq!(out.poses[0].1.pos_mm, [4_300, 5_000, 0]);
    // 同一位置没有墙就射。
    let out = host.step_ai(2_000, 0, &[(2, mid)], &me, &Flat { light: 0 });
    assert_eq!(out.hits.len(), 1);
}

#[test]
fn line_clear_checks_the_wall_between_endpoints_only() {
    let eye = |x| [x, 6_500, 0];
    assert!(!line_clear(&Walled, eye(6_500), eye(0)));
    assert!(line_clear(&Walled, eye(6_500), eye(4_500)), "墙在线外");
    assert!(line_clear(&Flat { light: 0 }, eye(6_500), eye(0)));
}

#[test]
fn melee_does_not_reach_players_on_another_level() {
    let g = Flat { light: 0 };
    let player = |feet_mm: i64| {
        [Target {
            key: 3,
            pos_mm: [0, 0],
            eye_y_mm: feet_mm + 1_620,
        }]
    };
    let mob = at(1_000, 0);
    // 怪站在 5 米高处。同一层、跳起来一格都打得到。
    for feet in [5_000, 6_000] {
        let mut host = open_empty(1);
        let out = host.step_ai(2_000, 0, &[(1, mob)], &player(feet), &g);
        assert_eq!(out.hits.len(), 1, "脚在 {feet}");
    }
    // 差三格够不着；差三十格连追都不追。
    let mut host = open_empty(1);
    let out = host.step_ai(2_000, 0, &[(1, mob)], &player(8_000), &g);
    assert!(out.hits.is_empty());
    let out = host.step_ai(2_000, 0, &[(1, mob)], &player(35_000), &g);
    assert!(out.hits.is_empty() && out.frozen.is_empty());
}

/// 安稳期里几乎不出远程怪，过后恢复平常的比例；落点和序号不受影响。
#[test]
fn calm_opening_thins_out_archers_until_it_ends() {
    let archers = |calm: Option<Calm>| {
        let mut host = CombatHost::new(7);
        if let Some(calm) = calm {
            host.set_calm(calm);
        }
        let mut seen = Vec::new();
        for i in 1..=200 {
            let now = i * SPAWN_INTERVAL_MS;
            let plan = host
                .plan_spawn(now, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
                .unwrap();
            seen.push((plan.feet, plan.kind == MOB_ARCHER_KIND));
            host.finish_spawn(&plan, None, now);
        }
        seen
    };
    let usual = archers(None);
    let calm = archers(Some(Calm {
        until_ms: 101 * SPAWN_INTERVAL_MS,
        archer_percent: 0,
    }));
    assert!(calm[..100].iter().all(|(_, archer)| !archer));
    assert!(usual[..100].iter().any(|(_, archer)| *archer));
    assert_eq!(calm[100..], usual[100..]);
    assert!(calm.iter().zip(&usual).all(|(a, b)| a.0 == b.0));
}
