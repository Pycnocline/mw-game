use mw_world::{coord, Coord};
use mw_worldgen::hash::{below, hash2};
use mw_worldgen::land::Species;
use mw_worldgen::tree_growth::planted_cells_varied;
use mw_worldgen::tree_shapes::Shape;
use mw_worldgen::trees::{planted_cells, planted_cells_varied as reexported};
use std::collections::HashSet;

fn crown_metrics(logs: &[[Coord; 3]], leaves: &[[Coord; 3]]) -> (Coord, Coord, Coord) {
    let top = logs.iter().map(|p| p[1]).max().unwrap();
    let x0 = logs[0][0];
    let z0 = logs[0][2];
    let max_dy = leaves.iter().map(|p| p[1] - top).max().unwrap();
    let max_r = leaves
        .iter()
        .map(|p| (p[0] - x0).abs().max((p[2] - z0).abs()))
        .max()
        .unwrap();
    (logs.len() as Coord, max_dy, max_r)
}

#[test]
fn planted_cells_varied_is_deterministic_and_reexported() {
    let a = planted_cells_varied(42, 7, 12, 64, -9, Species::Oak);
    let b = reexported(42, 7, 12, 64, -9, Species::Oak);
    assert_eq!(a, b);
}

#[test]
fn salt_and_coordinates_produce_distinct_trees() {
    let mut unique = HashSet::new();
    for salt in 0..40u64 {
        unique.insert(planted_cells_varied(123, salt, 0, 64, 0, Species::Oak));
    }
    assert!(unique.len() > 20, "unique={}", unique.len());

    let mut pos_unique = HashSet::new();
    for x in 0..20 {
        pos_unique.insert(planted_cells_varied(
            123,
            0,
            x * 7,
            64,
            x * 3,
            Species::Birch,
        ));
    }
    assert!(pos_unique.len() > 10, "pos_unique={}", pos_unique.len());
}

#[test]
fn species_shape_distributions_match_spec() {
    let samples = 1_000u64;

    let oak_canopy = (0..samples)
        .filter(|&s| {
            let (logs, leaves) = planted_cells_varied(9, s, 3, 60, -5, Species::Oak);
            crown_metrics(&logs, &leaves).1 == 3
        })
        .count();
    assert!((240..=360).contains(&oak_canopy), "oak_canopy={oak_canopy}");

    let birch_slender = (0..samples)
        .filter(|&s| {
            let (logs, leaves) = planted_cells_varied(9, s, 3, 60, -5, Species::Birch);
            crown_metrics(&logs, &leaves).1 == 2
        })
        .count();
    assert!(
        (640..=760).contains(&birch_slender),
        "birch_slender={birch_slender}"
    );

    for sp in [Species::Pine, Species::Redwood] {
        for s in 0..200u64 {
            let (logs, leaves) = planted_cells_varied(9, s, 3, 60, -5, sp);
            let (trunk, max_dy, max_r) = crown_metrics(&logs, &leaves);
            assert!((6..=9).contains(&trunk), "{sp:?} trunk={trunk}");
            assert_eq!(max_dy, 1);
            assert!(max_r <= 2);
        }
    }

    let steam_tall = (0..samples)
        .filter(|&s| {
            let (logs, leaves) = planted_cells_varied(9, s, 3, 60, -5, Species::Steam);
            let (trunk, _, max_r) = crown_metrics(&logs, &leaves);
            trunk >= 9 && max_r == 3
        })
        .count();
    assert!((540..=660).contains(&steam_tall), "steam_tall={steam_tall}");

    for sp in [Species::Violet, Species::Golden, Species::Rain] {
        for s in 0..100u64 {
            let (logs, leaves) = planted_cells_varied(9, s, 3, 60, -5, sp);
            let (trunk, max_dy, max_r) = crown_metrics(&logs, &leaves);
            assert!((4..=6).contains(&trunk));
            assert_eq!(max_dy, 1);
            assert!(max_r <= 2);
        }
    }
}

#[test]
fn outer_corner_pruning_works_and_stays_in_bounds() {
    let mut corner_total = 0usize;
    let mut corner_kept = 0usize;
    let base_y = 64;

    for salt in 0..300u64 {
        let (logs, leaves) = planted_cells_varied(77, salt, 0, base_y, 0, Species::Pine);
        let top = logs.iter().map(|p| p[1]).max().unwrap();
        let leaf_set: HashSet<[Coord; 3]> = leaves.iter().copied().collect();
        assert!(leaves.iter().all(|p| p[1] >= base_y));

        for &(dy, r) in Shape::Cone.crown() {
            for dz in -r..=r {
                for dx in -r..=r {
                    let inside = r < 2 || dx * dx + dz * dz <= r * r + r / 2;
                    let cell = [dx as Coord, top + dy as Coord, dz as Coord];
                    if !inside {
                        assert!(!leaf_set.contains(&cell));
                        continue;
                    }
                    let is_corner = r >= 2 && dy != 1 && dx * dx + dz * dz > r * r;
                    if is_corner {
                        corner_total += 1;
                        if leaf_set.contains(&cell) {
                            corner_kept += 1;
                        }
                    } else {
                        assert!(leaf_set.contains(&cell));
                    }
                }
            }
        }
    }

    assert!(corner_total > 0);
    let pruned = corner_total - corner_kept;
    let rate = pruned * 100 / corner_total;
    assert!(
        (20..=30).contains(&rate),
        "pruned={pruned}/{corner_total} ({rate}%)"
    );
}

#[test]
fn legacy_planted_cells_is_unchanged() {
    let (seed, x, y, z) = (555i64, coord(10), coord(70), coord(-8));
    let (min, count) = Shape::Round.trunk();
    let expected_trunk =
        (min + below(hash2(seed, 0x503, i64::from(x), i64::from(z)), count) as i64) as Coord;
    let (logs, leaves) = planted_cells(seed, x, y, z, Species::Oak);
    assert_eq!(logs.len() as Coord, expected_trunk);
    assert_eq!(logs.first().copied(), Some([x, y, z]));
    assert_eq!(logs.last().copied(), Some([x, y - 1 + expected_trunk, z]));
    // Shape::Round 层 (-2,2), (-1,2), (0,1), (1,1) -> 21 + 21 + 9 + 9 = 60
    assert_eq!(leaves.len(), 60);
}
