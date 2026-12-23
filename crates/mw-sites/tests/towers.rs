//! Tier 1B 五座高塔原型、剪影契约与跨区块结构支撑测试。

use mw_sites::{
    build_tower_ops, dist_sq_i128, sites_in_padded_rect, sites_in_rect, BlockPalette, ExclusionSet,
    Pass, PlanCtx, SiteStage, TowerArchetype, EXTRA_BLOCKS, SKYWATCH_MIN_RADIUS, TIER_SPECS,
    TOWER_EXTRA_BLOCKS, TOWER_VILLAGE_MIN_DIST,
};
use mw_world::{coord, BlockDef, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use mw_worldgen::{Palette, Slab, Stage, WorldGen};
use std::collections::{BTreeMap, BTreeSet};

fn full_palette() -> (Registry, BlockPalette, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for name in EXTRA_BLOCKS
        .iter()
        .copied()
        .chain(TOWER_EXTRA_BLOCKS.iter().copied())
    {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let wg = WorldGen::standard(2026, palette);
    (reg, bp, wg)
}

#[test]
fn all_five_towers_spawn_with_valid_silhouettes_and_spacing() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let mut seen = BTreeSet::new();
    for seed in [0i64, -17, 2026] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let all = sites_in_padded_rect(&ctx, -4000, -4000, 4000, 4000);
        let villages: Vec<_> = all
            .iter()
            .filter(|s| s.tier == mw_sites::Tier::Village)
            .collect();
        let towers: Vec<_> = all
            .iter()
            .filter(|s| s.tier == mw_sites::Tier::Tower)
            .collect();
        assert!(!towers.is_empty(), "seed {seed} 应生成 Tier 1B 高塔");
        for t in &towers {
            let arch = TowerArchetype::from_u16(t.archetype).expect("合法高塔原型编号");
            assert!(
                arch.is_valid_for([t.anchor[0], t.anchor[2]], &t.metrics),
                "seed {seed} {:?} 在非法生态 {:?} 生成",
                arch,
                t.metrics.dominant_biome
            );
            if arch == TowerArchetype::ChainSkywatch {
                let min_r2 = i128::from(SKYWATCH_MIN_RADIUS) * i128::from(SKYWATCH_MIN_RADIUS);
                let r2 = dist_sq_i128([t.anchor[0], t.anchor[2]], [0, 0]);
                assert!(r2 >= min_r2, "悬链浮空吊塔出现在 r < 400 区域");
            }
            for v in &villages {
                let min_d2 =
                    i128::from(TOWER_VILLAGE_MIN_DIST) * i128::from(TOWER_VILLAGE_MIN_DIST);
                let d2 = dist_sq_i128([t.anchor[0], t.anchor[2]], [v.anchor[0], v.anchor[2]]);
                assert!(
                    d2 >= min_d2,
                    "seed {seed} 高塔距村庄不足 {TOWER_VILLAGE_MIN_DIST}"
                );
            }
            seen.insert(arch);
        }
        let summaries = sites_in_rect(seed, &height, &climate, &ex, [-3200, -3200, 3200, 3200], 2);
        for s in summaries.iter().filter(|s| s.tier == 2) {
            let n = s.silhouette.len();
            assert!((3..=12).contains(&n), "高塔剪影数量 {n} 超出 3..=12");
            let [bmin, bmax] = s.bounds;
            for bx in &s.silhouette {
                for axis in 0..3 {
                    assert!(bx.min[axis] <= bx.max[axis], "退化 CoarseBox");
                    assert!(bx.min[axis] >= bmin[axis] && bx.max[axis] <= bmax[axis]);
                }
            }
        }
    }
    for arch in TowerArchetype::ALL {
        assert!(seen.contains(&arch), "多组种子中未见高塔原型 {:?}", arch);
    }
    assert_eq!(TIER_SPECS[mw_sites::Tier::Tower as usize].cell, 384);
    assert_eq!(TIER_SPECS[mw_sites::Tier::Tower as usize].max_radius, 40);
    assert_eq!(TIER_SPECS[mw_sites::Tier::Tower as usize].min_dist, 200);
}

#[test]
fn sites_in_rect_is_pure_and_never_loads_chunks() {
    struct PureGuardHeight(LayeredTerrain);
    impl HeightSource for PureGuardHeight {
        fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
            self.0.surface(seed, x, z)
        }
    }
    struct PureGuardClimate(LatticeClimate);
    impl ClimateSource for PureGuardClimate {
        fn biome(&self, seed: i64, x: i64, z: i64) -> mw_worldgen::biome::Biome {
            self.0.biome(seed, x, z)
        }
        fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
            self.0.tiers(seed, x, z)
        }
        fn node_spacing(&self) -> i64 {
            self.0.node_spacing()
        }
    }
    let h = PureGuardHeight(LayeredTerrain::default());
    let c = PureGuardClimate(LatticeClimate::default());
    let ex = ExclusionSet::empty();
    let a = sites_in_rect(2026, &h, &c, &ex, [-1500, -1500, 1500, 1500], 2);
    let b = sites_in_rect(2026, &h, &c, &ex, [1500, 1500, -1500, -1500], 2);
    assert_eq!(a, b, "反向角点查询必须严格一致且零区块依赖");
    assert!(a.iter().any(|s| s.tier == 2));
}

#[test]
fn tower_order_independence_and_structural_supports() {
    let (_reg, bp, wg) = full_palette();
    let ex = ExclusionSet::empty();
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -4000, -4000, 4000, 4000);
    let picked: Vec<_> = TowerArchetype::ALL
        .into_iter()
        .map(|arch| {
            let s = sites
                .iter()
                .copied()
                .find(|s| s.tier == mw_sites::Tier::Tower && s.archetype == arch as u16)
                .expect("每种高塔应有样本");
            (arch, s)
        })
        .collect();

    for (arch, site) in picked {
        let out = build_tower_ops(2026, &site, arch, &height, &bp);
        assert!(!out.ops.is_empty(), "{:?} 不应为空结构", arch);
        let [bmin, bmax] = site.bounds;
        let mut solid_pos = BTreeSet::new();
        for op in &out.ops {
            assert!((1..255).contains(&op.world[1]));
            assert!(op.world[0] >= bmin[0] && op.world[0] <= bmax[0]);
            assert!(op.world[2] >= bmin[2] && op.world[2] <= bmax[2]);
            if op.block != bp.air {
                solid_pos.insert(op.world);
            }
        }
        match arch {
            TowerArchetype::CantileverBeacon => {
                let corbels = out
                    .ops
                    .iter()
                    .filter(|op| op.pass == Pass::Foundation && op.block == bp.towers.log)
                    .count();
                assert!(corbels >= 4, "悬臂烽火信号塔必须包含牛腿托架");
            }
            TowerArchetype::CanyonViaduct => {
                let grounded = out
                    .ops
                    .iter()
                    .filter(|op| {
                        op.pass == Pass::Foundation
                            && op.world[1] <= height.surface(2026, op.world[0], op.world[2])
                    })
                    .count();
                assert!(grounded >= 20, "跨谷石拱门楼塔拱墩必须落底");
            }
            TowerArchetype::ChainSkywatch => {
                let anchors_grounded = out
                    .ops
                    .iter()
                    .filter(|op| {
                        op.pass == Pass::Foundation
                            && (op.world[0] - site.anchor[0]).abs() >= 9
                            && op.world[1] <= height.surface(2026, op.world[0], op.world[2])
                    })
                    .count();
                assert!(anchors_grounded >= 4, "悬链浮空吊塔 4 座地锚必须触地");
                assert!(solid_pos.iter().any(|p| p[1] >= site.anchor[1] + 24));
            }
            _ => {}
        }

        let stage_fwd = SiteStage::new(bp.clone(), ex.clone());
        let stage_rev = SiteStage::new(bp.clone(), ex.clone());
        let stage_shuf = SiteStage::new(bp.clone(), ex.clone());
        let gctx = mw_worldgen::GenCtx {
            seed: 2026,
            palette: &wg.palette,
            height: &height,
            climate: &climate,
            deposits: &*wg.deposits,
        };
        let (cx0, cy0, cz0) = (
            site.anchor[0].div_euclid(16) as i32,
            site.anchor[1].div_euclid(16) as i32,
            site.anchor[2].div_euclid(16) as i32,
        );
        let mut fwd = Vec::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                for dy in 0..=2 {
                    fwd.push(ChunkPos::new(
                        coord(cx0 + dx),
                        coord(cy0 + dy),
                        coord(cz0 + dz),
                    ));
                }
            }
        }
        let mut rev = fwd.clone();
        rev.reverse();
        let mut shuf = fwd.clone();
        shuf.sort_by_key(|p| {
            hash2(
                2026,
                0x5457,
                i64::from(p.x) * 31 + i64::from(p.y),
                i64::from(p.z),
            )
        });
        let run = |stage: &SiteStage, list: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
            list.iter()
                .map(|&p| {
                    let mut slab = Slab::new(p, mw_world::AIR);
                    stage.apply(&gctx, &mut slab);
                    ((p.x, p.y, p.z), digest(&slab.chunk))
                })
                .collect()
        };
        let df = run(&stage_fwd, &fwd);
        assert_eq!(df, run(&stage_rev, &rev), "{:?} 逆序摘要不一致", arch);
        assert_eq!(df, run(&stage_shuf, &shuf), "{:?} 随机序摘要不一致", arch);
    }
}
