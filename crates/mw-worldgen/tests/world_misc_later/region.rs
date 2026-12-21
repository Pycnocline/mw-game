use mw_worldgen::world_misc_later::region::*;

#[test]
fn surface_and_specialty_tiers() {
    assert_eq!(surface_tier("base:region_surface_near_rime"), Some(1));
    assert_eq!(surface_tier("base:region_surface_far_slag"), Some(2));
    assert_eq!(surface_tier("base:region_surface_deep_glow"), Some(3));
    assert_eq!(surface_tier("base:x"), None);
    assert_eq!(specialty_tier("base:item_specialty_reef_slag"), Some(4));
    assert_eq!(specialty_tier("base:item_specialty_far_ash"), Some(2));
}

#[test]
fn surface_pairs_with_specialty_and_slag_pool_blocks() {
    assert_eq!(
        paired_specialty("base:region_surface_far_ash").as_deref(),
        Some("base:item_specialty_far_ash")
    );
    assert_eq!(paired_specialty("base:stone"), None);
    const _: () = assert!(!SLAG_POOL_HURTS && SLAG_POOL_BLOCKS);
}
