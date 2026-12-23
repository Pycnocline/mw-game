//! 地面设施与新手保护的宿主测试：期望值按规则常量手算（尖桩伤害 2、减速 40%、捕兽夹伤害 4 与定身 3 秒、
//! 路障耐久 40、敌怪近战伤害 2、追击速度 2200 毫米每秒、保护期 600 秒），不从被测实现回填。
use mw_runtime::Coord;

use super::tests::{at, open_empty, open_fresh, Flat};
use super::*;

const MOB: &str = "base:mob_wanderer";

fn mob(host: &mut CombatHost, id: u64, cell: [Coord; 3]) {
    let [x, y, z] = cell;
    host.send(0, &format!("adopt {id} {MOB} {x} {y} {z} 10 10 0 -"));
}

fn player(x: i64) -> [Target; 1] {
    [Target {
        key: 3,
        pos_mm: [x, 0],
        eye_y_mm: 6_620,
    }]
}

#[test]
fn spike_hurts_and_slows_then_the_slow_wears_off() {
    let mut host = open_empty(1);
    host.sync_block(0, [3, 4, 3], "base:spike_stake");
    mob(&mut host, 1, [3, 5, 3]);
    let out = host.settle(1_000, &[]);
    assert_eq!(out.hits.len(), 1);
    assert_eq!(host.view().enemies[&1].fighter.hp, 8);
    let sites = &host.view().later.sites;
    assert_eq!(sites.speed_percent(1, 1_000), 60);
    // 敌人走开：不再受伤，减速到 3000 毫秒止，下一次结算清掉记录。
    host.send(1_000, "move 1 10 5 10");
    host.settle(2_000, &[]);
    assert_eq!(host.view().enemies[&1].fighter.hp, 8);
    assert_eq!(host.view().later.sites.speed_percent(1, 2_999), 60);
    host.settle(3_000, &[]);
    assert!(host.view().later.sites.status.is_empty());
}

#[test]
fn slow_scales_the_chase_step() {
    let g = Flat { light: 0 };
    let run = |slow: bool| {
        let mut host = open_empty(1);
        mob(&mut host, 1, [0, 5, 0]);
        if slow {
            host.send(0, "slow 1 0 40 5000");
        }
        host.step_ai(1_000, 1_000, &[(1, at(0, 0))], &player(10_000), &g)
            .poses[0]
            .1
            .pos_mm[0]
    };
    // 2200 毫米每秒走一秒；减速 40% 为 1320。
    assert_eq!(run(false), 2_200);
    assert_eq!(run(true), 1_320);
}

#[test]
fn snare_roots_for_three_seconds_and_kills_when_hp_runs_out() {
    let g = Flat { light: 0 };
    let mut host = open_empty(1);
    host.sync_block(0, [3, 4, 3], "base:snare_trap");
    mob(&mut host, 1, [3, 5, 3]);
    let out = host.settle(1_000, &[]);
    assert_eq!((out.hits[0].damage, out.killed.len()), (4, 0));
    assert!(host.view().later.sites.rooted(1, 3_999));
    assert!(!host.view().later.sites.rooted(1, 4_000));
    let pose = at(3_000, 3_000);
    let none = host.step_ai(2_000, 1_000, &[(1, pose)], &player(13_000), &g);
    assert!(none.poses.is_empty(), "定身期间不动");
    let some = host.step_ai(4_000, 1_000, &[(1, pose)], &player(13_000), &g);
    assert_eq!(some.poses.len(), 1);
    // 捕兽夹合拢后不再触发，直到扳手重新张开；生命只剩 4 的敌人被一击带走。
    let mut weak = open_empty(1);
    weak.sync_block(0, [3, 4, 3], "base:snare_trap");
    weak.send(0, &format!("adopt 2 {MOB} 3 5 3 4 10 0 -"));
    let out = weak.settle(1_000, &[]);
    assert_eq!(out.killed, vec![(2, 1)]);
    assert!(weak.view().enemies.is_empty());
}

#[test]
fn barricade_stops_the_chase_and_breaks_after_twenty_hits() {
    let g = Flat { light: 0 };
    let mut host = open_empty(1);
    host.sync_block(0, [2, 5, 0], "base:barricade");
    mob(&mut host, 1, [0, 5, 0]);
    let mut broken_at = None;
    for k in 1..=25u64 {
        let out = host.step_ai(k * 1_000, 1_000, &[(1, at(0, 0))], &player(10_000), &g);
        assert!(out.poses.iter().all(|(_, p)| p.pos_mm == at(0, 0).pos_mm));
        if !out.broken.is_empty() {
            assert_eq!(out.broken, vec![[2, 5, 0]]);
            broken_at = Some(k);
            break;
        }
    }
    // 耐久 40，每次 2 点，第 20 次打垮。
    assert_eq!(broken_at, Some(20));
    assert!(host.view().later.sites.barricades.is_empty());
    let free = host.step_ai(30_000, 1_000, &[(1, at(0, 0))], &player(10_000), &g);
    assert_eq!(free.poses[0].1.pos_mm[0], 2_200);
}

#[test]
fn spawn_protection_blocks_the_chase_until_it_ends_or_the_player_strikes() {
    let g = Flat { light: 0 };
    let mut host = open_fresh(1);
    mob(&mut host, 1, [0, 5, 0]);
    let step =
        |h: &mut CombatHost, now| h.step_ai(now, 1_000, &[(1, at(0, 0))], &player(5_000), &g);
    // 第一次见到玩家在 1000 毫秒，保护到 601000 毫秒前。
    assert!(step(&mut host, 1_000).frozen.is_empty());
    assert!(step(&mut host, 600_999).frozen.is_empty());
    assert_eq!(step(&mut host, 601_000).frozen, vec![1]);
    // 保护期内打出第一击则提前结束。
    let mut host = open_fresh(1);
    mob(&mut host, 1, [0, 5, 0]);
    assert!(step(&mut host, 1_000).frozen.is_empty());
    host.player_struck(2_000, 3);
    assert_eq!(step(&mut host, 3_000).frozen, vec![1]);
}

#[test]
fn a_revived_player_is_left_alone_for_a_while_or_until_striking() {
    let g = Flat { light: 0 };
    let step =
        |h: &mut CombatHost, now| h.step_ai(now, 1_000, &[(1, at(0, 0))], &player(5_000), &g);
    let mut host = open_fresh(1);
    mob(&mut host, 1, [0, 5, 0]);
    host.player_struck(0, 3);
    assert_eq!(step(&mut host, 1_000).frozen, vec![1]);
    host.player_revived(2_000, 3, 60_000);
    assert!(step(&mut host, 2_000).frozen.is_empty());
    assert!(host.fork().sheltered.contains_key(&3), "副本也认庇护");
    assert!(step(&mut host, 61_999).frozen.is_empty());
    assert_eq!(step(&mut host, 62_000).frozen, vec![1]);
    host.player_revived(70_000, 3, 60_000);
    host.player_struck(71_000, 3);
    assert_eq!(step(&mut host, 72_000).frozen, vec![1]);
}

#[test]
fn sync_block_is_idempotent_and_removes_sites_when_the_block_goes() {
    let mut host = open_empty(1);
    for _ in 0..2 {
        host.sync_block(0, [1, 5, 1], "base:barricade");
        host.sync_block(0, [4, 4, 4], "base:spike_stake");
    }
    assert_eq!(host.view().later.sites.barricades.len(), 1);
    assert_eq!(host.view().later.sites.spikes.len(), 1);
    let mut sites = host.sites();
    sites.sort();
    assert_eq!(
        sites,
        vec![
            ([1, 5, 1], SiteKind::Barricade),
            ([4, 4, 4], SiteKind::Spike)
        ]
    );
    host.sync_block(0, [1, 5, 1], "base:air");
    host.sync_block(0, [4, 4, 4], "base:stone");
    assert!(host.sites().is_empty());
}

#[test]
fn siren_alerts_players_in_range_only_when_powered() {
    let mut host = open_empty(1);
    host.sync_block(0, [0, 5, 0], "base:alarm_siren");
    let players = [(7, [10, 5, 0]), (8, [40, 5, 0])];
    assert!(host.siren_alerts(&players).is_empty());
    host.siren_power(0, [0, 5, 0], true);
    // 范围 32 格：10 格在内，40 格在外。
    assert_eq!(host.siren_alerts(&players), vec![([0, 5, 0], vec![7])]);
    // 整秒结算时一并给出；没过整秒就没有。
    assert!(host.settle(999, &players).alerted.is_empty());
    assert_eq!(
        host.settle(1_000, &players).alerted,
        vec![([0, 5, 0], vec![7])]
    );
}

#[test]
fn settle_is_the_same_whether_called_often_or_once_and_state_survives_save() {
    let make = || {
        let mut host = open_empty(1);
        host.sync_block(0, [3, 4, 3], "base:spike_stake");
        mob(&mut host, 1, [3, 5, 3]);
        host
    };
    let mut often = make();
    for t in (250..=5_000).step_by(250) {
        often.settle(t, &[]);
    }
    let mut once = make();
    let out = once.settle(5_000, &[]);
    // 每秒 2 点：10 点生命第 5 秒归零。
    assert_eq!(out.killed, vec![(1, 1)]);
    assert_eq!(often.view(), once.view());
    let mut live = make();
    live.settle(2_000, &[]);
    let bytes = live.save();
    let (back, note) = CombatHost::open(1, 2_000, Some(&bytes), &super::tests::NoBook).unwrap();
    assert!(note.is_none());
    assert_eq!(back.view(), live.view());
}
