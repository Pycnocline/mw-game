//! 无环两轮筛除不变量、排除区与远景摘要一致性测试。

use mw_sites::{
    dist_sq_i128, sites_in_padded_rect, sites_in_rect, BlockPalette, ExclusionSet, PlanCtx, Tier,
    KEEP_CLEAR, OVERRIDE_PAD, TOWER_VILLAGE_MIN_DIST, UNBREAKABLE_CONTRACT_BLOCKS,
};
use mw_world::Registry;
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::specialty::Override;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::Palette;

fn aabb_overlaps(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

#[test]
fn exclusions_and_sieve_invariants_hold_across_seeds() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let seeds = [0i64, -17, 2026, i64::MAX];
    for seed in seeds {
        let overrides = vec![
            Override {
                specialty: 0,
                x: 240,
                z: -180,
            },
            Override {
                specialty: 1,
                x: -320,
                z: 260,
            },
        ];
        let reserved = vec![[-600, -120, -420, 40], [300, 300, 480, 480]];
        let ex = ExclusionSet {
            spawn_xz: Some([12, -24]),
            keep_clear: KEEP_CLEAR,
            overrides: overrides.clone(),
            reserved_rects: reserved.clone(),
        };
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let sites = sites_in_padded_rect(&ctx, -1600, -1600, 1600, 1600);
        assert!(!sites.is_empty(), "seed {seed} 应有存活站点");

        for s in &sites {
            let p = s.padded_xz;
            // 出生点保护圈 keep_clear = 136。
            let sx = 12i64.clamp(p[0], p[2]);
            let sz = (-24i64).clamp(p[1], p[3]);
            let d2 = dist_sq_i128([12, -24], [sx, sz]);
            assert!(
                d2 > i128::from(KEEP_CLEAR) * i128::from(KEEP_CLEAR),
                "seed {seed} 站点 {:?} 侵入出生点保护圈",
                s.id
            );
            // Override 外扩 12 格。
            for o in &overrides {
                let box_o = [
                    o.x - OVERRIDE_PAD,
                    o.z - OVERRIDE_PAD,
                    o.x + OVERRIDE_PAD,
                    o.z + OVERRIDE_PAD,
                ];
                assert!(
                    !aabb_overlaps(p, box_o),
                    "seed {seed} 站点 {:?} 侵入保底点 {:?}",
                    s.id,
                    o
                );
            }
            // reserved_rects。
            for &r in &reserved {
                assert!(
                    !aabb_overlaps(p, r),
                    "seed {seed} 站点 {:?} 侵入保留矩形 {:?}",
                    s.id,
                    r
                );
            }
        }

        // 成对检查同级 min_dist、AABB_pad 无重叠，以及 Tower 距 Village >= 64。
        for i in 0..sites.len() {
            for j in (i + 1)..sites.len() {
                let (a, b) = (&sites[i], &sites[j]);
                assert!(
                    !aabb_overlaps(a.padded_xz, b.padded_xz),
                    "seed {seed} 站点 {} 与 {} 包围盒重叠",
                    a.id,
                    b.id
                );
                if a.tier == b.tier {
                    let min_d = i128::from(a.tier.spec().min_dist);
                    let d2 = dist_sq_i128([a.anchor[0], a.anchor[2]], [b.anchor[0], b.anchor[2]]);
                    assert!(
                        d2 >= min_d * min_d,
                        "seed {seed} 同级 {:?} 站点过近: d2={d2} < {}",
                        a.tier,
                        min_d * min_d
                    );
                }
                if (a.tier == Tier::Tower && b.tier == Tier::Village)
                    || (a.tier == Tier::Village && b.tier == Tier::Tower)
                {
                    let min_d = i128::from(TOWER_VILLAGE_MIN_DIST);
                    let d2 = dist_sq_i128([a.anchor[0], a.anchor[2]], [b.anchor[0], b.anchor[2]]);
                    assert!(
                        d2 >= min_d * min_d,
                        "seed {seed} 高塔距村庄不足 {TOWER_VILLAGE_MIN_DIST}"
                    );
                }
            }
        }
        // Rank 严格升序。
        assert!(sites.windows(2).all(|w| w[0].rank < w[1].rank));
    }
}

#[test]
fn site_summaries_stay_within_bounds_and_palette_fallbacks_work() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let summaries = sites_in_rect(2026, &height, &climate, &ex, [-1200, -1200, 1200, 1200], 4);
    assert!(!summaries.is_empty());
    for sum in &summaries {
        let [bmin, bmax] = sum.bounds;
        assert!(bmin[0] <= bmax[0] && bmin[1] <= bmax[1] && bmin[2] <= bmax[2]);
        assert!(!sum.silhouette.is_empty());
        for bx in &sum.silhouette {
            for axis in 0..3 {
                assert!(bx.min[axis] <= bx.max[axis]);
                assert!(bx.min[axis] >= bmin[axis] && bx.max[axis] <= bmax[axis]);
            }
        }
    }
    let only_high = sites_in_rect(2026, &height, &climate, &ex, [-1200, -1200, 1200, 1200], 1);
    assert!(only_high.iter().all(|s| s.tier <= 1));

    // 检查纯底座回退调色板（signals=None, late_cave=None）与不可破坏契约清单。
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    let bp = BlockPalette::from_lookup(&base, |_| None);
    assert!(bp.signals.is_none());
    assert!(bp.late_cave.is_none());
    for b in Biome::ALL {
        let t = bp.theme(b);
        assert_ne!(t.wall_primary, bp.air);
        assert_ne!(t.floor, bp.air);
    }
    for name in UNBREAKABLE_CONTRACT_BLOCKS {
        assert!(base.outer.block(name).is_some(), "缺少契约方块 {name}");
    }
}
