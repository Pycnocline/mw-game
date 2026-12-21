use mw_worldgen::world_misc_later::habitat::*;

#[test]
fn shield_radius_and_pylons() {
    assert_eq!(shield_radius(3), Some(8));
    assert_eq!(shield_radius(4), Some(16));
    assert_eq!(shield_radius(2), None);
    assert_eq!(effective_radius(3, 2), Some(12));
    // 最多 4 根立柱：8 + 4 × 2 = 16；多放不再扩。
    assert_eq!(effective_radius(3, 9), Some(16));
    assert_eq!(effective_radius(4, 4), Some(24));
}

#[test]
fn shield_cancels_irradiation_only_inside_and_powered() {
    assert_eq!(shield_cancels(3, true), 1);
    assert_eq!(shield_cancels(4, true), 2);
    assert_eq!(shield_cancels(4, false), 0);
    // 三级半径 8：距离平方 64 在内，65 在外。
    assert_eq!(irradiation_at(2, 3, true, 0, 64), 1);
    assert_eq!(irradiation_at(2, 3, true, 0, 65), 2);
    assert_eq!(irradiation_at(2, 4, true, 0, 0), 0);
    assert_eq!(irradiation_at(1, 4, true, 0, 0), 0);
    // 断电停止。
    assert_eq!(irradiation_at(2, 3, false, 0, 0), 2);
    // 立柱把三级范围扩到 10：距离平方 100 在内。
    assert_eq!(irradiation_at(2, 3, true, 1, 100), 1);
}

#[test]
fn scanner_and_headlamp() {
    assert_eq!(unprotected(3, 1), 2);
    assert_eq!(unprotected(1, 3), 0);
    const _: () = assert!(!HEADLAMP_USES_QUOTA);
    assert!(headlamp_on(true, true) && !headlamp_on(true, false) && !headlamp_on(false, true));
}
