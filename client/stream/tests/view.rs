mod common;
use common::{settle, streamer_lod, Shown};
use mw_stream::{rings_for, LodRing};
use mw_world::BlockPos;

#[test]
fn rings_scale_with_the_radius_and_vanish_for_small_views() {
    assert_eq!(
        rings_for(14),
        vec![LodRing { from: 7, step: 2 }, LodRing { from: 10, step: 4 }]
    );
    assert!(rings_for(7).is_empty());
    assert!(rings_for(2).is_empty());
}

#[test]
fn changing_the_view_radius_at_run_time_loads_and_unloads_chunks() {
    let at = BlockPos::new(8, 70, 8);
    let mut shown = Shown::default();
    let mut s = streamer_lod(7, 3, 4, 2, Vec::new());
    settle(&mut s, at, &mut shown);
    let small = s.stats().loaded;
    s.set_view(6);
    assert_eq!(s.view_radius(), 6);
    settle(&mut s, at, &mut shown);
    let large = s.stats().loaded;
    assert!(large > small, "{small} -> {large}");
    // Unloading lags the radius by one chunk, so shrink by two.
    s.set_view(2);
    settle(&mut s, at, &mut shown);
    assert!(
        s.stats().loaded < small,
        "{} not below {small}",
        s.stats().loaded
    );
}
