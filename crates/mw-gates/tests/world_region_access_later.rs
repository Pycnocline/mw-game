//! 区域通行后期组验收：读分片，驱动 `world_region_access_later`。期望值按 Issue 说明列手工推导。
mod world_later_support;
use mw_gates::world_region_access_later::*;
use mw_gates::{AccessError, Clearance, FuelCheck};
use world_later_support::*;

const G: &str = "world-region-access-later";

#[test]
fn shard_matches_plan() {
    assert_eq!(shard_ids(G), plan_ids(G));
    assert_eq!(shard_ids(G).len(), 16);
    assert!(has_readme(G));
    assert_eq!(
        (
            kind_count(G, "item"),
            kind_count(G, "block"),
            kind_count(G, "trigger")
        ),
        (5, 10, 1)
    );
}

#[test]
fn workbench_lists_each_missing_or_low_part() {
    assert!(assembly_gaps([Some(2), Some(2), Some(3), Some(2)], 2).is_empty());
    let gaps = assembly_gaps([Some(2), None, Some(1), Some(2)], 2);
    assert_eq!(
        gaps,
        vec![
            Gap::Missing(Part::Core),
            Gap::TooLow {
                part: Part::FuelTank,
                need: 2,
                have: 1
            }
        ]
    );
}

#[test]
fn fuel_loader_and_cargo_port_report_the_shortfall() {
    assert_eq!(fueling_shortfall(80, 50, 40, 60), (30, 0));
    assert_eq!(fueling_shortfall(10, 10, 10, 10), (0, 0));
    assert_eq!(cargo_port_missing(120, 100), Some(20));
    assert_eq!(cargo_port_missing(100, 100), None);
}

#[test]
fn cargo_loader_and_unloader_notices() {
    assert_eq!(load_cargo(50, 30), (30, None));
    assert_eq!(load_cargo(50, 0), (0, Some(HoldNotice::Full)));
    assert_eq!(unload_cargo(40, Some(25)), (25, None));
    assert_eq!(unload_cargo(0, Some(25)), (0, Some(HoldNotice::Empty)));
    assert_eq!(unload_cargo(40, None), (0, Some(HoldNotice::NoTarget)));
}

#[test]
fn region_panel_writes_destination_and_console_previews_fuel() {
    let row = select_region("far", 3, 5).unwrap();
    assert_eq!(
        (row.clearance, row.segments, row.surveyed),
        (Clearance(2), 3, 5)
    );
    assert!(select_region("nowhere", 1, 0).is_none());
    // 3 航段、载货 150：去程 3 × (40 + 10 × 2) = 180，返程空载 3 × 40 = 120。
    assert_eq!(
        console_preview(2, "far", 3, 150, 400),
        Some(Ok(FuelCheck::Enough))
    );
    assert_eq!(
        console_preview(2, "far", 3, 150, 200),
        Some(Ok(FuelCheck::ShortForReturn { missing: 100 }))
    );
    assert_eq!(
        console_preview(2, "far", 3, 150, 100),
        Some(Ok(FuelCheck::ShortForOutbound))
    );
    assert_eq!(
        console_preview(1, "far", 3, 0, 999),
        Some(Err(AccessError::InsufficientClearance { need: 2 }))
    );
    assert!(console_preview(1, "x", 3, 0, 9).is_none());
}

#[test]
fn flag_trophy_and_survey_gap() {
    assert!(plant_flag(false));
    assert!(!plant_flag(true));
    assert!(first_trip_trophy(Clearance(1), true));
    assert!(!first_trip_trophy(Clearance(1), false));
    assert!(!first_trip_trophy(Clearance(0), true));
    assert_eq!(blueprint_gap(3, 8), 5);
    assert_eq!(blueprint_gap(9, 8), 0);
}

#[test]
fn rover_needs_three_parts_and_never_traps_at_the_pad() {
    assert_eq!(assemble_rover(Some(2), true, true), Some(2));
    assert_eq!(assemble_rover(Some(3), true, true), Some(3));
    assert_eq!(assemble_rover(Some(3), false, true), None);
    assert_eq!(assemble_rover(None, true, true), None);
    assert_eq!(refuel(0, 50), (0, true));
    assert_eq!(refuel(30, 50), (30, true));
}
