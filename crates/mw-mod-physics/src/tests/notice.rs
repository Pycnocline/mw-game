//! 成批通知与逐格通知的排队结果一致，且不排不会动的格子。

use super::*;
use crate::PhysicsState;
use mw_world::coord;
use std::collections::BTreeMap;

/// 按坐标决定内容的杂乱场景：水、沙、花散在石头与空气之间。
fn scene() -> Host {
    let mut h = Host::new();
    let src = h.source();
    for y in 0_i32..12 {
        for z in -14..30 {
            for x in -14..30 {
                let roll = (x * 73_i32 + y * 151 + z * 199 + x * y * z).rem_euclid(97);
                let block = match roll {
                    0 => src,
                    1..=6 => h.sand,
                    7..=9 => h.flower,
                    10..=50 => STONE,
                    _ => AIR,
                };
                h.put([coord(x), coord(y), coord(z)], block);
            }
        }
    }
    h
}

/// 按定义逐格求出该排的重力与支撑格，不经过被测代码。
fn expected_fall(h: &Host, dug: &[Pos]) -> (usize, usize) {
    let (mut gravity, mut support) = (
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    );
    for &[x, y, z] in dug {
        for d in [[0, 0, 0], [0, 1, 0]] {
            let q = [x + d[0], y + d[1], z + d[2]];
            if h.block(q) == Some(h.sand) {
                gravity.insert(q);
            }
        }
        for d in [
            [0, 0, 0],
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let q = [x + d[0], y + d[1], z + d[2]];
            if h.block(q) == Some(h.flower) {
                support.insert(q);
            }
        }
    }
    (gravity.len(), support.len())
}

#[test]
fn a_batch_queues_exactly_what_cell_by_cell_notices_do() {
    let mut h = scene();
    // 跨区块边界的一个洞，留着零星的水、沙和花在边上。
    let mut dug = Vec::new();
    for y in 1..9 {
        for z in 9..21 {
            for x in 9..21 {
                dug.push([x, y, z]);
                h.put([x, y, z], AIR);
            }
        }
    }
    let mut each = PhysicsState::new();
    dug.iter().for_each(|&p| each.notify_changed(&h, p));
    let mut batch = PhysicsState::new();
    batch.notify_changed_many(&h, &dug);
    assert_eq!(each, batch);
    assert!(batch.pending_fluid() > 0);
    let (gravity, support) = expected_fall(&h, &dug);
    assert!(gravity > 0 && support > 0);
    assert_eq!(batch.pending_gravity(), gravity);
    assert_eq!(batch.pending_support(), support);
}

#[test]
fn digging_plain_stone_queues_nothing() {
    let mut h = Host::new();
    let mut dug = Vec::new();
    for y in -12..-2 {
        for z in -8..8 {
            for x in -8..8 {
                dug.push([x, y, z]);
                h.put([x, y, z], AIR);
            }
        }
    }
    let mut state = PhysicsState::new();
    state.notify_changed_many(&h, &dug);
    assert_eq!(
        (
            state.pending_fluid(),
            state.pending_gravity(),
            state.pending_support()
        ),
        (0, 0, 0)
    );
}

#[test]
fn water_proposed_earlier_in_the_same_advance_is_noticed() {
    let mut h = Host::new();
    let src = h.source();
    let mut dug = Vec::new();
    for y in -13..-3 {
        for x in 3..13 {
            dug.push([x, y, 5]);
            h.put([x, y, 5], AIR);
        }
    }
    // 水只在暂存里，世界里的这个区块没有流体。
    let over: BTreeMap<Pos, BlockId> = [([7, -8, 6], src)].into();
    let cells = crate::cells::Cells::with_over(&h, over);
    let changed: Vec<_> = dug.iter().map(|&p| bp(p)).collect();
    let mut each = PhysicsState::new();
    changed.iter().for_each(|&p| each.observe(&cells, &[p]));
    let mut batch = PhysicsState::new();
    batch.observe(&cells, &changed);
    assert_eq!(each, batch);
    assert!(batch.pending_fluid() > 0);
}
