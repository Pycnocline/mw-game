//! 洞穴刷怪：玩家在洞里时才刷，照亮就不刷。
use mw_runtime::Coord;

use super::ground::{Cell, Ground};
use super::tests::open_empty;

/// 一段水平洞穴：脚高 8 到 10 是空的，其余是岩石。
struct Cave {
    light: u8,
}

impl Ground for Cave {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell {
            solid: !(8..=10).contains(&p[1]),
            liquid: false,
        })
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        self.light
    }
    fn cavern(&self, feet: [Coord; 3]) -> bool {
        (8..=10).contains(&feet[1])
    }
}

#[test]
fn a_player_in_a_dark_cave_gets_cave_spawns_and_light_stops_them() {
    let host = open_empty(9);
    let at = [0.5, 8.0, 0.5];
    let plan = host
        .plan_spawn(5_000, 0, at, &Cave { light: 0 })
        .expect("黑暗洞穴会刷怪");
    assert_eq!(plan.feet[1], 8);
    assert!(host.plan_spawn(5_000, 0, at, &Cave { light: 14 }).is_none());
    // 玩家不在洞里（在上方地表）时，脚下的洞不刷。
    assert!(host
        .plan_spawn(5_000, 0, [0.5, 14.0, 0.5], &Cave { light: 0 })
        .is_none());
}
