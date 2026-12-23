//! 不刷敌怪的区域：落点在区域里就不出计划，区域撤掉后照常。
use mw_runtime::Coord;

use mw_mod_combat::host::{Cell, CombatHost, Ground};

/// 一片全黑的平地。
struct Flat;

impl Ground for Flat {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: p[1] < 64,
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn spawns_inside_a_quiet_zone_are_refused() {
    let mut host = CombatHost::new(7);
    let feet = [0.5, 64.0, 0.5];
    let plan = host
        .plan_spawn(100_000, 0, feet, &Flat)
        .expect("平地黑夜应能刷");
    host.set_quiet_zones(vec![([0, 64, 0], 24)]);
    assert!(host.plan_spawn(100_000, 0, feet, &Flat).is_none());
    // 落点在玩家 10 格外；半径 5 的区域挡不到。
    host.set_quiet_zones(vec![([0, 64, 0], 5)]);
    assert_eq!(host.plan_spawn(100_000, 0, feet, &Flat), Some(plan));
}
