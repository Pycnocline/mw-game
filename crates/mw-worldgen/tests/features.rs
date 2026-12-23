mod common;
use common::{make, ScopedDispatch};
use mw_world::{coord, BlockPos, ChunkPos, ChunkSource, Coord};
use mw_worldgen::spawn::{candidates, find_spawn_with_dispatch, Reject};
use mw_worldgen::{find_spawn, SpawnPreset};

fn count_in(
    seed: i64,
    cy: std::ops::RangeInclusive<i32>,
    pick: impl Fn(&mw_worldgen::Palette) -> Vec<mw_world::BlockId>,
) -> usize {
    let g = make(seed);
    let ids = pick(&g.palette);
    let mut n = 0;
    for cy in cy {
        for cz in -6..6 {
            for cx in -6..6 {
                let c = g.generate(ChunkPos::new(cx, coord(cy), cz));
                n += c.iter().filter(|(_, b)| ids.contains(b)).count();
            }
        }
    }
    n
}

#[test]
fn surface_has_water_trees_and_layers() {
    assert!(count_in(5, 3..=4, |p| vec![p.water]) > 0);
    let woods = |p: &mw_worldgen::Palette| {
        use mw_worldgen::land::Species::*;
        [Oak, Birch, Pine, Steam].map(|s| p.land.wood(s, (p.log, p.leaves)))
    };
    assert!(
        count_in(5, 3..=6, |p| woods(p).iter().map(|w| w.0).collect()) > 0,
        "no trees"
    );
    assert!(count_in(5, 3..=6, |p| woods(p).iter().map(|w| w.1).collect()) > 0);
    assert!(count_in(5, 0..=0, |p| vec![p.bedrock]) > 0);
}

#[test]
fn caves_and_ores_underground() {
    let g = make(5);
    let mut air_underground = 0;
    for cz in -4..4 {
        for cx in -4..4 {
            for cy in 1..3 {
                let c = g.generate(ChunkPos::new(cx, cy, cz));
                air_underground += 4096 - c.non_air();
            }
        }
    }
    assert!(air_underground > 500, "no caves: {air_underground}");
    let ore = count_in(5, 1..=4, |p| p.ore.to_vec());
    let roots = count_in(5, 1..=4, |p| p.root.to_vec());
    assert!(ore > 100, "ore {ore}");
    assert!(roots > 0, "roots {roots}");
}

#[test]
fn dug_out_blocks_are_part_of_chunk_not_regenerated() {
    // 世界核心保存修改：同一区块再次生成得到未修改版本。
    let g = make(3);
    let pos = ChunkPos::new(0, 3, 0);
    let mut c = g.generate(pos);
    let original = c.clone();
    let p = BlockPos::new(1, 48, 1);
    c.set(p.local(), mw_world::AIR);
    assert_eq!(
        g.generate(pos).iter().collect::<Vec<_>>(),
        original.iter().collect::<Vec<_>>()
    );
}

#[test]
fn spawn_is_stable_across_threads_and_passes_checks() {
    let g = make(1234);
    let p = SpawnPreset::default();
    let results: Vec<_> = [1, 2, 4, 8]
        .map(|t| find_spawn_with_dispatch(&g, &p, t, &ScopedDispatch(t), Ok))
        .into();
    assert!(results.windows(2).all(|w| w[0] == w[1]), "{results:?}");
    assert_eq!(results[0], find_spawn(&g, &p));
    if let Ok(s) = &results[0] {
        assert!(s.index < 81);
        assert!(candidates(&SpawnPreset::default()).contains(&s.candidate));
        let below = BlockPos::new(s.x as Coord, s.y as Coord - 1, s.z as Coord);
        let ground = g.generate(below.chunk());
        assert_ne!(ground.get(below.local()), g.palette.air);
    }
}

#[test]
fn spawn_failure_reports_all_candidates_without_extending_search() {
    let g = make(1234);
    // 不可能的平地要求：全部候选失败，且只检查预设内的候选。
    let p = SpawnPreset {
        patch: 252,
        ..SpawnPreset::default()
    };
    let err = find_spawn(&g, &p).unwrap_err();
    assert_eq!(err.candidates, 81);
    assert_eq!(err.reasons.len(), 81);
    assert!(err.reasons.iter().all(|(_, r)| *r == Reject::NoFlatPatch));
}

#[test]
fn many_seeds_find_a_spawn() {
    let ok = (0..6)
        .filter(|s| find_spawn(&make(*s), &SpawnPreset::default()).is_ok())
        .count();
    assert!(ok >= 1, "no seed produced a valid spawn");
}

#[test]
fn spawn_has_clear_headroom_and_open_surroundings() {
    for seed in 0..8 {
        let g = make(seed);
        let Ok(s) = find_spawn(&g, &SpawnPreset::default()) else {
            continue;
        };
        let at = |dx: i32, dy: i32, dz: i32| {
            let at = BlockPos::new(s.x as Coord, s.y as Coord, s.z as Coord);
            let b = at.offset([dx, dy, dz]);
            g.generate(b.chunk()).get(b.local())
        };
        // 脚在 y，眼睛约在 y+1.6：头顶 3 格和周围一圈 3 格内都是空气。
        assert!((0..=3).all(|d| at(0, d, 0) == g.palette.air), "seed {seed}");
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1), (-1, -1)] {
            // 脚边一格允许矮草花，其上必须是空气。
            let low = at(dx, 0, dz);
            assert!(
                low == g.palette.air || g.palette.decor.is_flora(low),
                "seed {seed}"
            );
            assert!(
                (1..=2).all(|d| at(dx, d, dz) == g.palette.air),
                "seed {seed}"
            );
        }
    }
}

mod guarantee {
    use super::{make, ScopedDispatch};
    use mw_world::{BlockPos, ChunkPos, ChunkSource, Coord};
    use mw_worldgen::guarantee::{
        find_spawn_guaranteed, find_spawn_guaranteed_with, plan, GuaranteePreset,
    };
    use mw_worldgen::specialty::{natural_sources, SPECIALTIES};
    use mw_worldgen::SpawnPreset;

    #[test]
    fn guaranteed_spawn_has_every_required_specialty_within_radius() {
        let g = make(1);
        let gp = GuaranteePreset::default();
        let (s, overrides) = find_spawn_guaranteed(&g, &SpawnPreset::default(), &gp).unwrap();
        let ctx = g.ctx();
        let r = gp.radius;
        for sp in 0..SPECIALTIES.len() {
            let natural = natural_sources(&ctx, sp, s.x - r, s.z - r, s.x + r, s.z + r)
                .iter()
                .any(|(x, z)| (x - s.x).pow(2) + (z - s.z).pow(2) <= r * r);
            let added = overrides
                .iter()
                .any(|o| o.specialty == sp && (o.x - s.x).pow(2) + (o.z - s.z).pow(2) <= r * r);
            assert!(natural || added, "specialty {sp} missing");
        }
    }

    fn tight() -> GuaranteePreset {
        // 缩小半径，迫使保底真正补充特产点。
        GuaranteePreset {
            radius: 450,
            ..GuaranteePreset::default()
        }
    }

    #[test]
    fn tight_radius_adds_overrides_repeatably_and_order_independent() {
        let sp = SpawnPreset::default();
        let (s, p) = find_spawn_guaranteed(&make(2), &sp, &tight()).unwrap();
        assert!(!p.is_empty(), "seed 2 should need an override");
        assert_eq!(
            find_spawn_guaranteed_with(&make(2), &sp, &tight(), 4, &ScopedDispatch(4)).unwrap(),
            (s, p.clone())
        );
        assert_eq!(plan(&make(2), (s.x, s.z), &tight()).unwrap(), p);
        let (mut g1, mut g2) = (make(2), make(2));
        g1.apply_guarantee(p.clone());
        g2.apply_guarantee(p.clone());
        let mut order: Vec<ChunkPos> = p
            .iter()
            .flat_map(|o| {
                let c = BlockPos::new(o.x as Coord, 60, o.z as Coord).chunk();
                (0..8).map(move |cy| ChunkPos::new(c.x, cy, c.z))
            })
            .collect();
        let fwd: Vec<_> = order
            .iter()
            .map(|c| mw_worldgen::digest(&g1.generate(*c)))
            .collect();
        order.reverse();
        let mut rev: Vec<_> = order
            .iter()
            .map(|c| mw_worldgen::digest(&g2.generate(*c)))
            .collect();
        rev.reverse();
        assert_eq!(fwd, rev);
    }

    #[test]
    fn override_places_specialty_block_at_surface() {
        let mut g = make(2);
        let (_, p) = find_spawn_guaranteed(&g, &SpawnPreset::default(), &tight()).unwrap();
        g.apply_guarantee(p.clone());
        assert!(!p.is_empty());
        for o in p {
            let y = g.height.surface(g.seed, o.x, o.z);
            let pos = BlockPos::new(o.x as Coord, y as Coord + 1, o.z as Coord);
            assert_eq!(
                g.generate(pos.chunk()).get(pos.local()),
                g.palette.specialty[o.specialty]
            );
        }
    }

    #[test]
    fn unsatisfiable_guarantee_fails_every_candidate_with_reason() {
        // 半径小于避让距离，补充点无处可放，缺项又无自然来源时整个搜索失败。
        let gp = GuaranteePreset {
            radius: 140,
            ..GuaranteePreset::default()
        };
        let err = find_spawn_guaranteed(&make(3), &SpawnPreset::default(), &gp).unwrap_err();
        assert_eq!(err.candidates, 81);
        assert!(err
            .reasons
            .iter()
            .any(|(_, r)| *r == mw_worldgen::Reject::NoSpecialty));
    }
}

mod scatter {
    use super::make;
    use mw_world::{coord, ChunkPos, ChunkSource};
    use mw_worldgen::scatter::ScatterStage;

    /// 一整根柱在某个深度带里的痕量矿块数，数实际生成的方块。
    fn counted(seed: i64, cx: i32, cz: i32, y0: i32, y1: i32, ore: mw_world::BlockId) -> usize {
        let g = make(seed);
        let mut n = 0;
        for cy in y0.div_euclid(16)..=y1.div_euclid(16) {
            let c = g.generate(ChunkPos::new(coord(cx), coord(cy), coord(cz)));
            n += c
                .iter()
                .filter(|(p, b)| {
                    let y = cy * 16 + i32::from(p.y);
                    *b == ore && (y0..=y1).contains(&y)
                })
                .count();
        }
        n
    }

    #[test]
    fn mid_band_gives_four_points_per_column_independent_of_order() {
        let stage = ScatterStage::default();
        let mut exact = 0;
        for seed in [1, 2, 3] {
            let g = make(seed);
            let ctx = g.ctx();
            for (cx, cz) in [(0, 0), (-3, 5), (7, -2), (12, 12)] {
                let mid = |c: i32| i64::from(c) * 16 + 8;
                // 海盆下面岩层太薄，放不下四个点；只测陆地列。
                if g.height.surface(seed, mid(cx), mid(cz)) < 60 {
                    continue;
                }
                let pts = stage.points(&ctx, 1, i64::from(cx), i64::from(cz));
                assert!(pts.len() >= 3, "{pts:?}");
                assert_eq!(pts, stage.points(&ctx, 1, i64::from(cx), i64::from(cz)));
                let cells: std::collections::BTreeSet<_> =
                    pts.iter().map(|p| (p.0, p.1, p.2)).collect();
                assert_eq!(cells.len(), pts.len(), "点互不重合");
                let have: usize = [5usize, 6]
                    .iter()
                    .map(|&o| counted(seed, cx, cz, 16, 39, g.palette.ore[o]))
                    .sum();
                // 点可能被矿床吞掉，但不会多出来；多数柱恰好等于点数加上矿床自带的痕量矿。
                assert!(have + 1 >= pts.len(), "{have} < {}", pts.len());
                if pts.len() == 4 {
                    exact += 1;
                }
            }
        }
        assert!(exact >= 8, "多数柱应取满 4 点：{exact}");
    }
}
