//! 读数牌、信息屏、阈值开关与光伏板玩法验收：读分片，驱动 `power_misc`。
//! 期望值取自 Issue 说明列（峰值 24、96，4 块低一级板等）并手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_power::power_misc::{
    solar_peak, InfoScreen, ReadoutPlate, ThresholdError, ThresholdSwitch, PANELS_PER_UPGRADE,
};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-misc/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-misc").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 5);
}

#[test]
fn solar_peaks_follow_issue_and_data() {
    // 二级 24 单位/秒；三级 96 单位/秒 = 4 × 24。
    assert_eq!(solar_peak("base:solar_panel_t2"), Some(24));
    assert_eq!(solar_peak("solar_panel_t3"), Some(96));
    assert_eq!(solar_peak("base:solar_panel_t1"), None);
    assert_eq!(PANELS_PER_UPGRADE, 4);
    assert_eq!(
        solar_peak("solar_panel_t3"),
        Some(24 * u64::from(PANELS_PER_UPGRADE))
    );
    for e in shard().entries {
        if let Some(peak) = solar_peak(&e.id) {
            assert_eq!(e.fields["peak_per_s"], peak, "{}", e.id);
            assert_eq!(e.fields["compose"]["count"], 4, "{}", e.id);
        }
    }
}

#[test]
fn shard_tiers_match_issue_table() {
    let tiers: Vec<_> = shard().entries.iter().map(|e| e.tier).collect();
    assert_eq!(tiers, [Some(0), Some(2), Some(2), Some(2), Some(3)]);
}

#[test]
fn plate_shows_exactly_one_reading() {
    let mut p = ReadoutPlate::new();
    assert_eq!(p.shown(), None);
    p.select(7, 1);
    p.select(7, 2);
    assert_eq!(p.shown(), Some((7, 2)));
}

#[test]
fn screen_lists_many_objects_and_readings_without_duplicates() {
    let mut s = InfoScreen::new();
    assert!(s.add(1, 0));
    assert!(s.add(1, 1));
    assert!(s.add(2, 0));
    assert!(!s.add(1, 0));
    assert_eq!(s.rows(), &[(1, 0), (1, 1), (2, 0)]);
    assert!(s.remove(1, 1));
    assert!(!s.remove(1, 1));
    assert_eq!(s.rows(), &[(1, 0), (2, 0)]);
}

#[test]
fn threshold_has_hysteresis() {
    let mut t = ThresholdSwitch::new(20, 80).unwrap();
    // 读数序列 → 期望输出：落在 [20, 80] 内保持原状，越界才翻转。
    let seq = [
        (50, false),
        (80, false),
        (81, true),
        (50, true),
        (20, true),
        (19, false),
        (50, false),
        (100, true),
        (0, false),
    ];
    for (reading, want) in seq {
        assert_eq!(t.update(reading), want, "reading {reading}");
        assert_eq!(t.output(), want);
    }
    assert_eq!(
        ThresholdSwitch::new(5, 4),
        Err(ThresholdError::LowAboveHigh)
    );
    assert!(ThresholdSwitch::new(5, 5).is_ok());
}
