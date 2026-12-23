//! 宿主规则的测试：期望值按规则手算，不从被测实现回填。
use super::*;
use mw_runtime::{coord, ActorPose, Coord, Residency};
use std::collections::BTreeSet;

/// 地面在 y < 5 的整片实心，光照由字段给定。
pub(super) struct Flat {
    pub light: u8,
}

impl Ground for Flat {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        if p[0].abs() > 200 || p[2].abs() > 200 {
            return None;
        }
        Some(Cell {
            solid: p[1] < 5,
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        self.light
    }
}

pub(super) struct NoBook;

impl ActorLookup for NoBook {
    fn actor(&self, _: u64) -> Option<ActorInfo> {
        None
    }
}

struct Book(Vec<(u64, ActorInfo)>);

impl ActorLookup for Book {
    fn actor(&self, id: u64) -> Option<ActorInfo> {
        self.0.iter().find(|(i, _)| *i == id).map(|(_, a)| *a)
    }
}

pub(super) fn at(x: i32, z: i32) -> ActorPose {
    ActorPose {
        pos_mm: [coord(x), 5_000, coord(z)],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}

/// 空宿主，玩家 0 至 9 的新手保护已结束（这些测试考察追击本身，保护另有测试）。
pub(super) fn open_empty(seed: u64) -> CombatHost {
    let mut host = open_fresh(seed);
    for key in 0..10 {
        host.player_struck(0, key);
    }
    host
}

/// 空宿主，保护期照常。
pub(super) fn open_fresh(seed: u64) -> CombatHost {
    CombatHost::open(seed, 0, None, &Book(vec![])).unwrap().0
}

#[test]
fn spawn_waits_for_interval_cap_and_darkness() {
    let host = open_empty(9);
    let dark = Flat { light: 0 };
    let me = [0.5, 5.0, 0.5];
    assert!(host.plan_spawn(4_999, 0, me, &dark).is_none());
    assert!(host
        .plan_spawn(5_000, MAX_HOSTILE_MOBS, me, &dark)
        .is_none());
    assert!(host.plan_spawn(5_000, 0, me, &Flat { light: 15 }).is_none());
    let plan = host.plan_spawn(5_000, 0, me, &dark).unwrap();
    assert_eq!(plan.idx, 0);
    // 地面顶在 y = 5，脚位就是 5；序号 0 的方向由骰子定，落点离玩家恰好约 10 格。
    assert_eq!(plan.feet[1], 5);
    let d = ((plan.feet[0] * plan.feet[0] + plan.feet[2] * plan.feet[2]) as f64).sqrt();
    assert!((8.0..=12.0).contains(&d), "距离 {d}");
}

#[test]
fn failed_spawn_still_consumes_the_index_and_time() {
    let mut host = open_empty(9);
    let plan = host
        .plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
        .unwrap();
    host.finish_spawn(&plan, None, 5_000);
    assert_eq!(
        (host.view().spawn_counter, host.view().last_spawn_ms),
        (1, 5_000)
    );
    assert!(host.view().enemies.is_empty());
    let next = host
        .plan_spawn(10_000, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
        .unwrap();
    assert_eq!(next.idx, 1);
}

#[test]
fn spawned_mob_takes_the_planned_index_for_its_dice() {
    let mut host = open_empty(9);
    let plan = host
        .plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
        .unwrap();
    host.finish_spawn(&plan, Some(7), 5_000);
    let mob = &host.view().enemies[&7];
    assert_eq!(mob.pos, plan.feet);
    let elite = roll_elite(9, plan.idx, plan.dist);
    assert_eq!(mob.elite, elite);
    let want = if elite.is_some() {
        Residency::Persistent
    } else {
        Residency::Ephemeral
    };
    assert_eq!(plan.residency, want);
}

#[test]
fn mob_chases_waits_and_strikes_on_cooldown() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let me = [Target {
        key: 3,
        pos_mm: [0, 0],
        eye_y_mm: 6_620,
    }];
    // 远处的怪只闲逛，不追不打；12 格内开始追，一秒走 2200 毫米。
    let far = at(20_000, 0);
    let out = host.step_ai(1_000, 1_000, &[(1, far)], &me, &g);
    assert_eq!((out.idle, out.frozen, out.poses), (vec![1], vec![], vec![]));
    let near = at(6_000, 0);
    let out = host.step_ai(1_000, 1_000, &[(2, near)], &me, &g);
    assert_eq!(out.frozen, vec![2]);
    assert_eq!(out.poses.len(), 1);
    assert_eq!(out.poses[0].1.pos_mm, [3_800, 5_000, 0]);
    assert!(out.hits.is_empty());
    // 贴身：基础伤害 2，之后一秒内不再出手，满一秒再出手。
    let close = at(1_000, 0);
    let out = host.step_ai(2_000, 50, &[(2, close)], &me, &g);
    assert_eq!(
        out.hits,
        vec![MobHit {
            mob: 2,
            player: 3,
            damage: 2
        }]
    );
    assert_eq!(host.view().enemies[&2].last_attack_ms, 2_000);
    assert!(host
        .step_ai(2_999, 50, &[(2, close)], &me, &g)
        .hits
        .is_empty());
    assert_eq!(
        host.step_ai(3_000, 50, &[(2, close)], &me, &g).hits.len(),
        1
    );
}

#[test]
fn nearest_player_is_chosen_with_ties_to_the_lower_key() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    let t = |key, x| Target {
        key,
        pos_mm: [x, 0],
        eye_y_mm: 6_620,
    };
    let pose = at(0, 0);
    let out = host.step_ai(5_000, 0, &[(1, pose)], &[t(9, 1_000), t(4, -1_000)], &g);
    assert_eq!(out.hits[0].player, 4);
    let out = host.step_ai(9_000, 0, &[(1, pose)], &[t(9, 800), t(4, -1_000)], &g);
    assert_eq!(out.hits[0].player, 9);
}

#[test]
fn strike_reduces_health_by_the_weapon_and_kills_with_loot() {
    let mut host = open_empty(1);
    let pose = at(0, 0);
    assert_eq!(host.strike(0, 5, &pose, None), Strike::Hit);
    assert_eq!(
        host.view().enemies[&5].fighter.hp,
        BASE_MOB_HP - FIST_DAMAGE
    );
    assert_eq!(host.strike(0, 5, &pose, Some(IRON_SWORD)), Strike::Hit);
    assert_eq!(host.view().enemies[&5].fighter.hp, 2);
    assert_eq!(
        host.strike(0, 5, &pose, Some(WOODEN_SWORD)),
        Strike::Killed {
            loot: 1,
            powder: 0,
            affixes: 0
        }
    );
    assert!(host.view().enemies.is_empty());
    assert_eq!(host.view().kills, 1);
}

#[test]
fn gone_mobs_are_dropped_without_a_kill() {
    let mut host = open_empty(1);
    host.strike(0, 5, &at(0, 0), None);
    host.strike(0, 6, &at(0, 0), None);
    host.sync_gone(10, &BTreeSet::from([6]));
    assert_eq!(host.view().enemies.keys().copied().collect::<Vec<_>>(), [6]);
    assert_eq!(host.view().kills, 0);
}

#[test]
fn save_and_open_round_trip_and_legacy_import() {
    let mut host = open_empty(1);
    host.strike(0, 5, &at(3_000, 4_000), Some(WOODEN_SWORD));
    let bytes = host.save();
    assert!(is_current_layout(&bytes));
    let (back, note) = CombatHost::open(1, 0, Some(&bytes), &Book(vec![])).unwrap();
    assert!(note.is_none());
    assert_eq!(back.view(), host.view());
    assert_eq!(back.save(), bytes);

    // 旧布局：编号 11 在台账里是敌怪，12 不在台账，13 是别的种类。
    let mut w = mw_runtime::Writer::new();
    w.u32(1).u64(7).u64(35_000).u32(3);
    for id in [11u64, 12, 13] {
        w.u64(id).u32(4).u32(10).u32(0).u64(900).u8(0);
    }
    let book = Book(vec![
        (
            11,
            ActorInfo {
                is_mob: true,
                pos_mm: [1_500, 6_000, -2_500],
            },
        ),
        (
            13,
            ActorInfo {
                is_mob: false,
                pos_mm: [0; 3],
            },
        ),
    ]);
    let (old, _) = CombatHost::open(1, 0, Some(&w.finish()), &book).unwrap();
    assert_eq!(old.view().enemies.len(), 1);
    let mob = &old.view().enemies[&11];
    assert_eq!(
        (mob.pos, mob.fighter.hp, mob.last_attack_ms),
        ([1, 6, -3], 4, 900)
    );
    assert_eq!(
        (old.view().spawn_counter, old.view().last_spawn_ms),
        (7, 35_000)
    );
    assert!(old.view().regen_on_hit);
}

#[test]
fn unreadable_current_state_starts_empty_with_a_note() {
    let mut w = mw_runtime::Writer::new();
    w.u32(3).bytes(&[0xff, 0xff]);
    let (host, note) = CombatHost::open(1, 0, Some(&w.finish()), &Book(vec![])).unwrap();
    assert!(note.is_some());
    assert!(host.view().enemies.is_empty());
    assert!(CombatHost::open(1, 0, Some(&[9, 0, 0, 0]), &Book(vec![])).is_err());
}

/// 实心山体，y 在 8 到 10 之间有一层洞腔；洞里光照为 0。
struct Hill;

impl Ground for Hill {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 20 && !(8..=10).contains(&p[1]),
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn spawn_never_picks_a_cavity_under_the_surface() {
    let host = open_empty(9);
    // 玩家在山脚，往下找落点会先碰到洞腔；头顶封着岩石，不能刷。
    assert!(host.plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Hill).is_none());
    // 同样的暗处换成露天地表则能刷。
    assert!(host
        .plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
        .is_some());
}

#[test]
fn night_darkens_the_open_sky_for_spawning() {
    assert_eq!(sky_penalty(0, false), 0);
    assert_eq!(sky_penalty(0, true), NIGHT_SKY_PENALTY);
    assert_eq!(sky_penalty(15, true), 15, "更暗的天气不被夜间值冲淡");
    // 满天光扣完夜间值后，应落在刷怪亮度上限以内。
    assert!(mw_combat::can_spawn_hostile(15 - sky_penalty(0, true)));
    assert!(!mw_combat::can_spawn_hostile(15 - sky_penalty(0, false)));
}
