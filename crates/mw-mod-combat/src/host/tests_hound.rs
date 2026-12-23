//! 工作犬的测试：驯服、跟随、吠叫、倒下与刷出，期望值按规则手算。
use mw_runtime::Coord;

use super::tests::{at, open_empty, Flat, NoBook};
use super::*;
use std::collections::BTreeSet;

fn tamed_hound(host: &mut CombatHost, id: u64) {
    host.send(0, &format!("hound_add {id}"));
    for _ in 0..3 {
        host.feed_hound(0, id, HOUND_TAME_ITEM);
    }
}

fn adopt(host: &mut CombatHost, id: u64, kind: &str, x: i32) {
    host.send(0, &format!("adopt {id} {kind} {x} 5 0 10 10 0 -"));
}

#[test]
fn three_fat_in_a_row_tame_and_a_wrong_item_starts_over() {
    let mut host = open_empty(1);
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Void);
    host.send(0, "hound_add 1");
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Progress(1));
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Progress(2));
    assert_eq!(host.feed_hound(0, 1, "bone"), Feed::Reset);
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Progress(1));
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Progress(2));
    assert_eq!(host.feed_hound(0, 1, "fat"), Feed::Tamed);
    // 已驯服：再喂什么都还是驯服的。
    assert_eq!(host.feed_hound(0, 1, "bone"), Feed::Tamed);
}

#[test]
fn tamed_hound_walks_toward_the_owner_two_cells_a_second_however_often_it_is_stepped() {
    let g = Flat { light: 0 };
    let owner = [10, 5, 0];
    let start = at(500, 500);
    let (mut a, mut b) = (open_empty(1), open_empty(1));
    tamed_hound(&mut a, 1);
    tamed_hound(&mut b, 1);
    // 一次走完一秒（1 秒内跨过 2 个 500 毫秒节拍），每节拍一格，从 (0,5,0) 走到 (2,5,0)。
    let once = a.step_hounds(2_000, 1_000, &[(1, start)], owner, &g);
    assert_eq!(once.poses.len(), 1);
    assert_eq!(once.poses[0].1.pos_mm, [2_500, 5_000, 500]);
    assert_eq!(once.poses[0].1.yaw_mdeg, 90_000);
    // 拆成两次半秒：结果相同。
    let first = b.step_hounds(1_500, 500, &[(1, start)], owner, &g);
    let second = b.step_hounds(2_000, 500, &[(1, first.poses[0].1)], owner, &g);
    assert_eq!(second.poses[0].1, once.poses[0].1);
}

#[test]
fn hound_stays_near_the_owner_and_untamed_or_downed_hounds_do_not_follow() {
    let g = Flat { light: 0 };
    let mut host = open_empty(1);
    tamed_hound(&mut host, 1);
    let start = at(500, 500);
    // 离主人 3 格以内不动。
    assert!(host
        .step_hounds(2_000, 1_000, &[(1, start)], [3, 5, 0], &g)
        .poses
        .is_empty());
    // 未驯服的不跟。
    host.send(0, "hound_add 2");
    assert!(host
        .step_hounds(2_000, 1_000, &[(2, start)], [10, 5, 0], &g)
        .poses
        .is_empty());
    // 倒下 60 秒：2 秒时被打，61.5 秒仍倒着，62 秒起恢复。
    assert!(host.hurt_hound(2_000, 1));
    assert!(host
        .step_hounds(61_500, 500, &[(1, start)], [10, 5, 0], &g)
        .poses
        .is_empty());
    assert_eq!(
        host.step_hounds(62_000, 500, &[(1, start)], [10, 5, 0], &g)
            .poses
            .len(),
        1
    );
}

#[test]
fn hound_does_not_climb_a_cliff_it_cannot_step_onto() {
    // 前方一格的地面比脚下高 3 格：最多上一格，走不上去就原地不动。
    struct Cliff;
    impl Ground for Cliff {
        fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
            Some(Cell {
                solid: p[1] < if p[0] >= 1 { 8 } else { 5 },
                liquid: false,
            })
        }
        fn light(&self, _: [Coord; 3]) -> u8 {
            0
        }
    }
    let mut host = open_empty(1);
    tamed_hound(&mut host, 1);
    let out = host.step_hounds(2_000, 1_000, &[(1, at(500, 500))], [10, 5, 0], &Cliff);
    assert!(out.poses.is_empty());
}

#[test]
fn hound_barks_at_the_nearest_hostile_within_eight_cells_with_a_direction_and_a_gap() {
    let g = Flat { light: 0 };
    let mut host = open_empty(1);
    tamed_hound(&mut host, 1);
    // 近处一只瞬移幼体（中立）不算；僵尸在东 6 格，另一只在东 12 格。
    adopt(&mut host, 10, MOB_BLINKER_KIND, 2);
    adopt(&mut host, 11, MOB_WANDERER_KIND, 6);
    adopt(&mut host, 12, MOB_WANDERER_KIND, 12);
    let start = at(500, 500);
    let out = host.step_hounds(2_000, 0, &[(1, start)], [0, 5, 0], &g);
    assert_eq!(out.barks.len(), 1);
    assert_eq!(out.barks[0].hound, 1);
    assert_eq!(out.barks[0].bark.target, [6, 5, 0]);
    assert_eq!(out.barks[0].bark.direction, Compass::E);
    // 5 秒内不再吠；5 秒后再吠。
    assert!(host
        .step_hounds(6_999, 0, &[(1, start)], [0, 5, 0], &g)
        .barks
        .is_empty());
    assert_eq!(
        host.step_hounds(7_000, 0, &[(1, start)], [0, 5, 0], &g)
            .barks
            .len(),
        1
    );
    // 倒下就不吠。
    host.hurt_hound(7_000, 1);
    assert!(host
        .step_hounds(20_000, 0, &[(1, start)], [0, 5, 0], &g)
        .barks
        .is_empty());
}

#[test]
fn hound_state_survives_save_and_gone_hounds_are_forgotten() {
    let mut host = open_empty(1);
    tamed_hound(&mut host, 1);
    host.send(0, "hound_add 2");
    host.hurt_hound(5_000, 1);
    let (back, note) = CombatHost::open(1, 0, Some(&host.save()), &NoBook).unwrap();
    assert!(note.is_none());
    assert_eq!(back.view().later.hounds, host.view().later.hounds);
    assert!(back.view().later.hounds[&1].tamed());
    assert!(back.view().later.hounds[&1].is_down(64_999));
    // 台账里没有了的工作犬从战斗状态里清掉。
    host.sync_gone(0, &BTreeSet::from([2]));
    assert_eq!(
        host.view().later.hounds.keys().copied().collect::<Vec<_>>(),
        [2]
    );
}

#[test]
fn hounds_only_appear_from_stage_four_and_are_kept_not_counted_as_hostile() {
    let mut host = open_empty(1);
    let mut kinds = BTreeSet::new();
    for stage in [3u8, 4] {
        host.set_stage(stage);
        let mut found = false;
        for i in 0..400u64 {
            let now = u64::from(stage) * 10_000_000 + 5_000 * (i + 1);
            let plan = host
                .plan_spawn(now, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
                .unwrap();
            if plan.kind == HOUND_KIND {
                found = true;
                assert_eq!(plan.residency, mw_runtime::Residency::Persistent);
                host.finish_spawn(&plan, Some(900 + i), now);
                // 记入驯服状态而不是敌怪表，刷怪序号照样前进。
                assert!(host.view().later.hounds.contains_key(&(900 + i)));
                assert!(!host.view().enemies.contains_key(&(900 + i)));
                assert_eq!(host.view().spawn_counter, plan.idx + 1);
                break;
            }
            kinds.insert(plan.kind);
            host.finish_spawn(&plan, None, now);
        }
        assert_eq!(found, stage == 4, "阶段 {stage}");
    }
    assert!(!kinds.contains(HOUND_KIND));
}
