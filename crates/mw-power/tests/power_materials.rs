//! 设备组件玩法验收：读分片，驱动 `power_materials` 公开接口。
//! 期望值按设计文档第 4 节规则手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_power::power_materials::{assemble, supply_status, AssembleError, Assembly, Component};
use mw_power::TermStatus;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-materials/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn asm(hull: u8, board: u8, drive: Option<u8>, fluid: Option<u8>) -> Assembly {
    Assembly {
        hull,
        board,
        drive,
        fluid,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-materials").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 31);
}

#[test]
fn shard_tier_matches_id_suffix() {
    for e in shard().entries {
        let t: u8 = e.id.rsplit("_t").next().unwrap().parse().unwrap();
        assert_eq!(e.tier, Some(t), "{}", e.id);
        assert_eq!(e.fields["tier"], t, "{}", e.id);
    }
}

#[test]
fn hull_sets_supply_cap() {
    // 2 级机壳：2 级线路通过，3 级线路过压。
    assert_eq!(supply_status(2, 2), TermStatus::Ok);
    assert_eq!(supply_status(2, 0), TermStatus::Ok);
    assert_eq!(supply_status(2, 3), TermStatus::Overvoltage);
    let cap = assemble(&asm(2, 2, None, None), 1).unwrap();
    assert_eq!((cap.device_tier, cap.max_supply_tier), (2, 2));
}

#[test]
fn board_adds_stations_up_to_two() {
    // 基础 1 工位：板等于设备级加 0，高 1 级加 1，高 2 级加 2，高 4 级仍只加 2。
    let st = |board| assemble(&asm(2, board, None, None), 1).unwrap().stations;
    assert_eq!((st(2), st(3), st(4), st(6)), (1, 2, 3, 3));
}

#[test]
fn drive_one_above_unlocks_overclock() {
    let oc = |drive| {
        assemble(&asm(3, 3, Some(drive), None), 1)
            .unwrap()
            .overclock
    };
    assert!(!oc(3));
    assert!(oc(4));
    assert!(oc(7));
}

#[test]
fn one_below_derates_two_below_refuses() {
    // 设备 3 级，板 4 级本可加工位，但 2 级驱动件拖后腿：1 工位且不超频。
    let cap = assemble(&asm(3, 4, Some(2), None), 2).unwrap();
    assert_eq!(cap.derated, vec![Component::Drive]);
    assert_eq!((cap.stations, cap.overclock), (1, false));
    assert_eq!(
        assemble(&asm(3, 1, None, None), 2),
        Err(AssembleError::TooLow(Component::Board))
    );
    assert_eq!(
        assemble(&asm(3, 3, None, Some(1)), 2),
        Err(AssembleError::TooLow(Component::Fluid))
    );
}

#[test]
fn fluid_tier_is_exposed_and_range_checked() {
    assert_eq!(
        assemble(&asm(1, 1, None, Some(1)), 1).unwrap().fluid_tier,
        Some(1)
    );
    assert_eq!(
        assemble(&asm(1, 8, None, None), 1),
        Err(AssembleError::TierOutOfRange(Component::Board))
    );
}
