use super::*;
use mw_coord::{coord, Coord};

fn region(x: Coord, z: Coord) -> RegionKey {
    RegionKey { x, z, shift: 2 }
}

#[test]
fn disabled_never_samples_or_counts() {
    let h = Hotspots::new();
    assert!(!h.begin_tick());
    assert_eq!(h.report(5)["ticks"], 0);
}

#[test]
fn samples_every_nth_tick() {
    let h = Hotspots::new();
    h.set_enabled(true);
    h.set_sample_every(4);
    let hits = (0..8).filter(|_| h.begin_tick()).count();
    assert_eq!(hits, 2);
    let r = h.report(5);
    assert_eq!(
        (r["ticks"].clone(), r["sampled_ticks"].clone()),
        (8.into(), 2.into())
    );
}

#[test]
fn ranks_regions_and_sites_by_total_time() {
    let h = Hotspots::new();
    h.set_enabled(true);
    h.system("a", 3_000_000, 5);
    h.system("b", 9_000_000, 1);
    let mut b = Batch::default();
    b.site("a", region(0, 0), (1, 2, 3), 1_000);
    b.site("a", region(-1, 2), (-5, 2, 130), 8_000);
    b.site("a", region(-1, 2), (-6, 2, 130), 2_000);
    h.flush(b);
    let r = h.report(2);
    assert_eq!(r["systems"][0]["system"], "b");
    assert_eq!(r["regions"][0]["region"], serde_json::json!([-1, 2]));
    assert_eq!(r["regions"][0]["block_min"], serde_json::json!([-64, 128]));
    assert_eq!(r["sites"][0]["pos"], serde_json::json!([-5, 2, 130]));
    assert_eq!(r["regions"][0]["calls"], 2);
}

#[test]
fn site_table_is_bounded_and_reset_clears() {
    let h = Hotspots::new();
    h.set_enabled(true);
    let mut b = Batch::default();
    for i in 0..(SITE_CAP as i32 * 2 + 10) {
        b.site("a", region(0, 0), (coord(i), 0, 0), 1 + i as u64);
    }
    h.flush(b);
    assert!(h.report(usize::MAX)["sites"].as_array().unwrap().len() <= SITE_CAP);
    assert_eq!(h.report(1)["sites"][0]["pos"][0], SITE_CAP as i32 * 2 + 9);
    h.reset();
    assert!(h.report(5)["sites"].as_array().unwrap().is_empty());
}
