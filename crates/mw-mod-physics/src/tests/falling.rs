//! 重力方块逐格下落：N 步恰好落 N 格、整根沙柱同步下移、不同推进切法一致。

use super::schedule::settle;
use super::*;
use crate::{encode_v1, PhysicsState, FALL_STEP_MS};
use mw_world::coord;

#[test]
fn single_sand_falls_exactly_one_cell_per_step() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    host.put([0, 6, 0], host.sand);
    state.notify_changed(&host, [0, 6, 0]);

    // 独立推导：石头地面在 y = -1，从 y = 6 出发，第 step 步后恰在 y = 6 - step。
    for step in 1..=6u64 {
        let p = state.advance(&host, step * FALL_STEP_MS);
        host.apply(&p);
        let y = 6 - step as i32;
        assert_eq!(state.fall_steps(), step);
        assert_eq!(
            host.get([0, coord(y), 0]),
            host.sand,
            "第 {step} 步沙在 y = {y}"
        );
        assert_eq!(
            host.get([0, coord(y + 1), 0]),
            air(),
            "第 {step} 步原格已是空气"
        );
        assert_eq!(state.pending_gravity(), 1);
    }
    // 第 7 步在 y = 0 确认已落稳并出队。
    let p = state.advance(&host, 7 * FALL_STEP_MS);
    host.apply(&p);
    assert!(p.sets.is_empty());
    assert_eq!(host.get([0, 0, 0]), host.sand);
    assert_eq!(state.pending_gravity(), 0);
}

#[test]
fn sand_column_drops_together_one_cell_per_step() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    for y in 5..=7 {
        host.put([2, y, 2], host.sand);
    }
    for y in 5..=7 {
        state.notify_changed(&host, [2, y, 2]);
    }

    // 独立推导：整根三格沙柱同时入队，第 step 步后整体位于 [5 - step, 7 - step]。
    for step in 1..=5u64 {
        let p = state.advance(&host, step * FALL_STEP_MS);
        host.apply(&p);
        for y in (5 - step as i32)..=(7 - step as i32) {
            assert_eq!(
                host.get([2, coord(y), 2]),
                host.sand,
                "第 {step} 步 y = {y}"
            );
        }
        assert_eq!(host.get([2, coord(8 - step as i32), 2]), air());
        let below = 4 - step as i32;
        assert_eq!(
            host.get([2, coord(below), 2]),
            if below >= 0 { air() } else { STONE }
        );
    }
    // 第 6 步沙柱底部落在 y = 0，保持 y = 0..=2 不变。
    let p = state.advance(&host, 6 * FALL_STEP_MS);
    host.apply(&p);
    assert!(p.sets.is_empty());
    for y in 0..=2 {
        assert_eq!(host.get([2, y, 2]), host.sand);
    }
    assert_eq!(state.pending_gravity(), 0);
}

#[test]
fn falling_state_matches_across_different_advance_splits() {
    let setup = || {
        let mut host = Host::new();
        let mut state = PhysicsState::new();
        for p in [[2, 6, 2], [2, 7, 2], [2, 8, 2], [4, 5, 4]] {
            host.put(p, host.sand);
        }
        for p in [[2, 6, 2], [2, 7, 2], [2, 8, 2], [4, 5, 4]] {
            state.notify_changed(&host, p);
        }
        (host, state)
    };

    // 切法 A：模拟不均匀帧间隔（16/33/60 ms 混合）。
    let mut a = setup();
    for t in [16, 33, 60, 100, 145, 180] {
        let p = a.1.advance(&a.0, t);
        a.0.apply(&p);
    }
    // 切法 B：一次追到 180 ms（恰 3 步）。
    let mut b = setup();
    settle(&mut b.0, &mut b.1, 180);
    // 切法 C：按 60 ms 固定步长推进 3 次。
    let mut c = setup();
    for step in 1..=3u64 {
        let p = c.1.advance(&c.0, step * FALL_STEP_MS);
        c.0.apply(&p);
    }

    assert_eq!(encode_v1(&a.1), encode_v1(&b.1));
    assert_eq!(encode_v1(&b.1), encode_v1(&c.1));
    assert_eq!(a.0.snapshot(8), b.0.snapshot(8));
    assert_eq!(b.0.snapshot(8), c.0.snapshot(8));
    // 独立推导：3 步后沙柱在 3..=5，单颗沙在 2。
    for y in 3..=5 {
        assert_eq!(a.0.get([2, y, 2]), a.0.sand);
    }
    assert_eq!(a.0.get([4, 2, 4]), a.0.sand);
}

#[test]
fn sand_breaks_on_non_full_block_after_falling_one_cell_per_step() {
    let mut host = Host::new();
    let mut state = PhysicsState::new();
    host.put([3, 0, 3], host.flower);
    host.put([3, 3, 3], host.sand);
    state.notify_changed(&host, [3, 0, 3]);
    state.notify_changed(&host, [3, 3, 3]);

    // 第 1、2 步下落到 y = 2、y = 1；第 3 步碰到 y = 0 的花后碎掉。
    let p1 = state.advance(&host, FALL_STEP_MS);
    host.apply(&p1);
    assert!(p1.broke.is_empty());
    assert_eq!(host.get([3, 2, 3]), host.sand);

    let p2 = state.advance(&host, 2 * FALL_STEP_MS);
    host.apply(&p2);
    assert!(p2.broke.is_empty());
    assert_eq!(host.get([3, 1, 3]), host.sand);

    let p3 = state.advance(&host, 3 * FALL_STEP_MS);
    host.apply(&p3);
    assert_eq!(p3.broke, vec![([3, 1, 3], host.sand)]);
    assert_eq!(host.get([3, 1, 3]), air());
    assert_eq!(host.get([3, 0, 3]), host.flower);
    assert_eq!(state.pending_gravity(), 0);
}
