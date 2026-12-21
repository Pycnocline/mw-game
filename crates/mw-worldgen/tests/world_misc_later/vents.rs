use mw_worldgen::world_misc_later::vents::*;

#[test]
fn vents_and_cap() {
    assert_eq!(vent_fluid("base:surface_vent_near"), Some("brine"));
    assert_eq!(
        vent_fluid("base:surface_vent_far"),
        Some("geothermal_water")
    );
    assert_eq!(vent_fluid("base:x"), None);
    const _: () = assert!(!VENT_HURTS && !CAP_COUNTS_AS_DEVICE);
    // 每 10 秒 1 份：9,999 毫秒 0 份，10,000 毫秒 1 份，60 秒 6 份，不衰减。
    assert_eq!(cap_units(0, 9_999), 0);
    assert_eq!(cap_units(0, 10_000), 1);
    assert_eq!(cap_units(5_000, 65_000), 6);
    assert_eq!(cap_units(100, 50), 0);
}

#[test]
fn probes_range_and_reveal() {
    assert_eq!(probe_range(1), Some(48));
    assert_eq!(probe_range(2), Some(96));
    assert_eq!(probe_range(3), Some(160));
    assert_eq!(probe_range(4), None);
    assert!(in_range(1, 48 * 48) && !in_range(1, 48 * 48 + 1));
    let r1 = reveal(1);
    assert!(r1.position_and_kind && !r1.reserve_ratio && !r1.initial_and_rate);
    let r2 = reveal(2);
    assert!(r2.reserve_ratio && !r2.initial_and_rate);
    assert!(reveal(3).initial_and_rate);
}

#[test]
fn canister_and_pump_trophy() {
    assert_eq!(canister_fill(0, 250), 100);
    assert_eq!(canister_fill(70, 50), 30);
    assert_eq!(canister_fill(100, 10), 0);
    assert!(
        first_pump_trophy(3600, 3600) && !first_pump_trophy(3599, 3600) && !first_pump_trophy(5, 0)
    );
}
