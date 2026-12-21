use mw_worldgen::world_misc_later::reef::*;

#[test]
fn core_theme_and_no_large_zone() {
    assert_eq!(theme_of("base:reef_core_slag"), Some(Theme::Slag));
    assert_eq!(theme_of("base:x"), None);
    const _: () = assert!(!CORE_BREAKABLE);
    let c = [0, 64, 0];
    assert!(large_device_blocked(c, [4, 64, -4]));
    assert!(large_device_blocked(c, [0, 68, 0]));
    assert!(!large_device_blocked(c, [5, 64, 0]));
    assert!(!large_device_blocked(c, [0, 70, 0]));
}

#[test]
fn gauge_shows_theme_radius_and_cluster() {
    let g = gauge(
        "base:reef_core_crystal",
        24,
        vec!["base:item_specialty_reef_crystal".into()],
        5000,
        7,
    )
    .unwrap();
    assert_eq!(g.theme, Theme::Crystal);
    assert_eq!(
        (g.radius, g.cluster_capacity, g.cluster_recovery_per_s),
        (24, 5000, 7)
    );
    assert!(gauge("base:nope", 1, vec![], 0, 0).is_none());
    assert!(first_reef_trophy(true, true) && !first_reef_trophy(true, false));
}
