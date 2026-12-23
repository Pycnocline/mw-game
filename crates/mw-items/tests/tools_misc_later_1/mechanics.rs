//! 延展杖与伸缩臂的玩法验收。

use super::entry;
use super::world::wall;
use mw_coord::Coord;
use mw_items::tools_misc_later_1::bridge::*;
use mw_items::tools_misc_later_1::wand::*;
use mw_items::tools_misc_later_1::wand_edit::*;

fn plan(
    limit: u32,
    lock: AxisLock,
    mode: FluidMode,
    w: &dyn Fn((Coord, Coord, Coord)) -> Cell,
) -> Vec<(Coord, Coord, Coord)> {
    wand_plan(limit, (0, 0, 1), Axis::Z, 1, lock, mode, w)
}

#[test]
fn wand_tiers_place_9_25_64() {
    let w = wall(None);
    for (limit, id, want) in [
        (WAND_WOOD_LIMIT, "base:wand_wood", 9),
        (WAND_COPPER_LIMIT, "base:wand_copper", 25),
        (WAND_STEEL_LIMIT, "base:wand_steel", 64),
    ] {
        let cells = plan(limit, AxisLock::None, FluidMode::Stop, &w);
        assert_eq!(cells.len(), want);
        assert_eq!(entry(id)["fields"]["place_limit"], want);
        assert_eq!(entry(id)["fields"]["durability_cost"], 0);
        let mut sorted = cells.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), want, "位置不重复");
        assert!(
            cells.contains(&(0, 0, 1)) && !cells.contains(&(4, 3, 1)),
            "只放同种方块的面"
        );
    }
    // 墙面共 11×6 = 66 格，减去一格异种方块 = 65：钢杖 64 块已逼近但仍被上限截断。
    assert_eq!(plan(100, AxisLock::None, FluidMode::Stop, &w).len(), 65);
    assert_eq!(wand_place_count(25, 10, 40), 10);
    assert_eq!(wand_place_count(9, 50, 4), 4);
}

#[test]
fn wand_axis_lock_restricts_direction() {
    let w = wall(None);
    // 起点 (0,0,1)：x 向有 -5..=5 共 11 格，y 向有 0..=5 共 6 格，水平面 z 方向无面可贴。
    assert_eq!(plan(99, AxisLock::EastWest, FluidMode::Stop, &w).len(), 11);
    assert_eq!(plan(99, AxisLock::Vertical, FluidMode::Stop, &w).len(), 6);
    assert_eq!(
        plan(99, AxisLock::Horizontal, FluidMode::Stop, &w).len(),
        11
    );
    assert!(
        plan(99, AxisLock::NorthSouth, FluidMode::Stop, &w).len() == 1,
        "法线轴不能延展，只剩起点"
    );
    assert!(!AxisLock::Vertical.allows(Axis::X) && AxisLock::None.allows(Axis::Y));
}

#[test]
fn wand_fluid_mode() {
    let still = Cell::Fluid {
        still: true,
        under_surface: true,
    };
    let w = wall(Some(((1, 0, 1), still)));
    // 遇流体停止：沿东西向从 0 向东在 x=1 被挡，只剩 0 与西侧 -1..-5 共 6 格。
    assert_eq!(plan(99, AxisLock::EastWest, FluidMode::Stop, &w).len(), 6);
    // 穿过流体：静止且在水面下方的水格也放置，恢复 11 格。
    assert_eq!(
        plan(99, AxisLock::EastWest, FluidMode::PassThrough, &w).len(),
        11
    );
    let flowing = Cell::Fluid {
        still: false,
        under_surface: true,
    };
    let w2 = wall(Some(((1, 0, 1), flowing)));
    assert_eq!(
        plan(99, AxisLock::EastWest, FluidMode::PassThrough, &w2).len(),
        6
    );
    let surface = Cell::Fluid {
        still: true,
        under_surface: false,
    };
    let w3 = wall(Some(((1, 0, 1), surface)));
    assert_eq!(
        plan(99, AxisLock::EastWest, FluidMode::PassThrough, &w3).len(),
        6
    );
}

#[test]
fn wand_undo_only_own_placements() {
    let mut h = WandHistory::new();
    h.record(1, vec![(0, 0, 0), (1, 0, 0)]);
    h.record(2, vec![(5, 0, 0)]);
    h.record(1, vec![(9, 9, 9)]);
    h.record(1, vec![]);
    let u = h.undo(1).unwrap();
    assert_eq!((u.cells, u.refund), (vec![(9, 9, 9)], 1));
    let u = h.undo(1).unwrap();
    assert_eq!((u.cells.len(), u.refund), (2, 2));
    assert!(h.undo(1).is_none());
    assert_eq!(h.undo(2).unwrap().cells, vec![(5, 0, 0)]);
}

#[test]
fn wand_mirror_keeps_limit() {
    let cells = [(1, 0, 0), (2, 0, 0)];
    let m = mirrored_plan(&cells, Axis::X, 0, 4);
    assert_eq!(m, vec![(1, 0, 0), (-1, 0, 0), (2, 0, 0), (-2, 0, 0)]);
    assert_eq!(
        mirrored_plan(&cells, Axis::X, 0, 3).len(),
        3,
        "不改变数量上限"
    );
    assert_eq!(mirrored_plan(&[(0, 0, 0)], Axis::X, 0, 9), vec![(0, 0, 0)]);
    assert_eq!(mirror_pos((3, 4, 5), Axis::Z, 2), (3, 4, -1));
}

#[test]
fn bridge_arm_steps_every_250ms() {
    assert_eq!((BRIDGE_CAPACITY, BRIDGE_STEP_MS), (64, 250));
    assert_eq!(entry("base:bridge_arm")["fields"]["step_ms"], 250);
    let mut a = BridgeArm::new();
    assert_eq!(a.load(70), 6);
    assert_eq!(a.stock(), 64);
    a.set_signal(true);
    assert!(a.advance(249, true, true).is_empty());
    assert_eq!(a.advance(1, true, true), vec![BridgeStep::Extended]);
    assert_eq!(a.advance(750, true, true).len(), 3);
    assert_eq!((a.stock(), a.placed()), (60, 4));
    assert_eq!(a.load(10), 10, "总量含已放出的块，不超过 64");
    assert!(a.advance(250, false, true).is_empty(), "前方被占则不放");
    a.set_signal(false);
    assert!(
        a.advance(250, true, false).is_empty(),
        "最前端不是自己放的不收回"
    );
    assert_eq!(a.advance(500, true, true), vec![BridgeStep::Retracted; 2]);
    assert_eq!((a.stock(), a.placed()), (62, 2));
}

#[test]
fn bridge_arm_stops_when_out_of_stock() {
    let mut a = BridgeArm::new();
    a.load(3);
    a.set_signal(true);
    assert_eq!(a.advance(1000, true, true).len(), 3);
    assert_eq!((a.stock(), a.placed()), (0, 3));
}
