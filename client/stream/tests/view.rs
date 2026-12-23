mod common;
use common::{settle, streamer_lod, Shown};
use mw_coord::Coord;
use mw_stream::{rings_for, ChunkStreamer, LodRing};
use mw_world::BlockPos;

#[test]
fn rings_scale_with_the_radius_and_vanish_for_small_views() {
    assert_eq!(
        rings_for(14, 7),
        vec![LodRing { from: 7, step: 2 }, LodRing { from: 10, step: 4 }]
    );
    assert!(rings_for(2, 2).is_empty());
}

#[test]
fn a_larger_detail_distance_pushes_the_coarse_rings_out_or_removes_them() {
    // Close to the radius there is one ring, at the detail distance.
    assert_eq!(rings_for(12, 10), vec![LodRing { from: 10, step: 2 }]);
    // Covering (almost) the whole radius means no coarse meshes at all.
    assert!(rings_for(12, 11).is_empty());
    assert!(rings_for(12, 32).is_empty());
    // The rings never start before the detail distance and grow outward.
    for (radius, detail) in [(16, 4), (20, 8), (32, 12), (24, 2)] {
        let rings = rings_for(radius, detail);
        assert_eq!(rings[0].from, detail.max(2));
        assert!(rings
            .windows(2)
            .all(|w| w[0].from < w[1].from && w[0].step < w[1].step));
        assert!(rings.iter().all(|r| r.from < radius));
    }
}

#[test]
fn changing_the_view_radius_at_run_time_loads_and_unloads_chunks() {
    let at = BlockPos::new(8, 70, 8);
    let mut shown = Shown::default();
    let mut s = streamer_lod(7, 3, 4, 2, Vec::new());
    settle(&mut s, at, &mut shown);
    let small = s.stats().loaded;
    s.set_view(6, 4);
    assert_eq!(s.view_radius(), 6);
    settle(&mut s, at, &mut shown);
    let large = s.stats().loaded;
    assert!(large > small, "{small} -> {large}");
    // Unloading lags the radius by one chunk, so shrink by two.
    s.set_view(2, 2);
    settle(&mut s, at, &mut shown);
    assert!(
        s.stats().loaded < small,
        "{} not below {small}",
        s.stats().loaded
    );
}

/// 画着叶簇的区块。
fn bushy_chunks(shown: &Shown) -> Vec<[Coord; 3]> {
    let card = |v: &mw_scene::voxel::ChunkVertex| mw_scene::voxel::vertex::flags::is_card(v.flags);
    let mut keys: Vec<_> = shown
        .meshes
        .iter()
        .filter(|(_, m)| m.opaque.vertices.iter().any(card))
        .map(|(k, _)| *k)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn bushy_leaves_follow_the_player_and_switch_off_at_run_time() {
    follows_the_player(common::streamer_with_bushy_leaves(3, 4));
}

#[test]
fn petals_follow_the_player_where_no_leaves_grow() {
    let petals = mw_world::Petals {
        texture: 1,
        cell: 0,
        height: 10,
    };
    let flowers = move |f: &mut mw_world::BlockFinish| f.petals = Some(petals);
    follows_the_player(common::streamer_with_near_details(3, 4, flowers));
}

fn follows_the_player(mut s: ChunkStreamer) {
    let mut shown = Shown::default();
    let at = |x| BlockPos::new(x, 8, 8);
    settle(&mut s, at(8), &mut shown);
    assert!(bushy_chunks(&shown).is_empty(), "默认不画");
    s.set_bushy(1);
    settle(&mut s, at(8), &mut shown);
    assert_eq!(bushy_chunks(&shown), [[0, 0, 0]]);
    // 走开两格区块：新位置补上，旧位置撤掉。
    settle(&mut s, at(40), &mut shown);
    assert_eq!(bushy_chunks(&shown), [[2, 0, 0]]);
    s.set_bushy(0);
    settle(&mut s, at(40), &mut shown);
    assert!(bushy_chunks(&shown).is_empty());
}
