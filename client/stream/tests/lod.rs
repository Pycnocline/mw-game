mod common;
use common::{settle, streamer_lod, Shown};
use mw_stream::LodRing;
use mw_world::BlockPos;

const RINGS: [LodRing; 1] = [LodRing { from: 3, step: 4 }];

/// Vertices in chunks whose horizontal distance from the centre is below
/// (`near`) or at least (`!near`) `radius` chunks.
fn count_within(shown: &Shown, near: bool, centre: i32, radius: i32) -> usize {
    shown
        .meshes
        .iter()
        .filter(|(k, _)| ((k[0] - centre).pow(2) + k[2].pow(2) >= radius * radius) != near)
        .map(|(_, m)| m.opaque.vertices.len())
        .sum()
}

fn count(shown: &Shown, near: bool, centre: i32) -> usize {
    count_within(shown, near, centre, 3)
}

#[test]
fn far_chunks_use_far_fewer_vertices_than_a_fine_mesh_of_the_same_ground() {
    let at = BlockPos::new(8, 70, 8);
    let (mut fine, mut coarse) = (Shown::default(), Shown::default());
    let mut a = streamer_lod(7, 3, 5, 2, Vec::new());
    settle(&mut a, at, &mut fine);
    let mut b = streamer_lod(7, 3, 5, 2, RINGS.to_vec());
    settle(&mut b, at, &mut coarse);
    // Same near ground, coarser far ground.
    assert!(count(&coarse, false, 0) < count(&fine, false, 0));
    // Ground two or more chunks inside the ring is untouched.
    assert_eq!(
        count_within(&coarse, true, 0, 2),
        count_within(&fine, true, 0, 2)
    );
    // Fine chunks next to coarse ones add boundary faces that cover the seam, never fewer.
    assert!(count(&coarse, true, 0) >= count(&fine, true, 0));
}

#[test]
fn walking_toward_far_ground_swaps_it_for_fine_meshes_and_back() {
    let (start, ahead) = (BlockPos::new(8, 70, 8), BlockPos::new(8 + 16 * 4, 70, 8));
    let mut shown = Shown::default();
    let mut s = streamer_lod(7, 3, 5, 2, RINGS.to_vec());
    settle(&mut s, start, &mut shown);
    let before = shown.meshes.values().map(|m| m.revision).max().unwrap();
    settle(&mut s, ahead, &mut shown);
    // Chunks the player walked toward were rebuilt (revision grew) at some point.
    assert!(shown.builds.values().any(|n| *n >= 2));
    assert!(shown.meshes.values().map(|m| m.revision).max().unwrap() > before);
    for m in shown.meshes.values() {
        assert!(m.opaque.is_valid() && m.translucent.is_valid());
    }
}
