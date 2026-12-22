//! 按周期动作的受控方块读到的停机状态。

use mw_circuit::{Cell, Gate, Look, Piece, Site};
use std::collections::BTreeSet;

#[test]
fn holds_are_read_at_the_period_boundary_whatever_the_call_length() {
    // 反相器和延时 4 首尾相接，每 10 步一个来回，漏斗贴在线上。每 400 毫秒看一次有没有被停住。
    let watch = |call: u64| {
        let mut site = Site::new();
        site.edit([1, 0, 0], Some(Piece::Gate(Gate::Inverter, Look::Off, 3)));
        site.edit([2, 0, 0], Some(Piece::Gate(Gate::Delay(4), Look::Off, 3)));
        for (x, z) in [(3, 0), (3, 1), (2, 1), (1, 1), (0, 1), (0, 0)] {
            site.edit([x, 0, z], Some(Piece::Wire(0)));
        }
        site.edit([4, 0, 0], Piece::parse("base:hopper_floor"));
        site.advance(0, &[]);
        let mut seen: Vec<(u64, BTreeSet<Cell>)> = Vec::new();
        for now in (call..=8_000).step_by(call as usize) {
            site.advance(now, &[]);
            seen.extend(site.held_every(400));
        }
        seen
    };
    let want = watch(50);
    assert_eq!(want.len(), 20);
    let held = want.iter().filter(|s| !s.1.is_empty()).count();
    assert!((5..=15).contains(&held), "{held}");
    for call in [16, 100, 400, 1_000, 8_000] {
        assert_eq!(watch(call), want, "每次推进 {call} 毫秒");
    }
}
