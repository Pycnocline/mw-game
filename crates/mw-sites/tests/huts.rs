//! Tier 3 六类小屋原型生态门控、结构地形适配与顺序无关测试。

use mw_sites::{
    apply_safety_to_chunk, build_hut_ops, dist_sq_i128, sites_in_padded_rect, waymarker_in_cell,
    BlockPalette, ExclusionSet, HutArchetype, Pass, PlanCtx, SiteStage, Tier, EXTRA_BLOCKS,
    HUT_WEIGHTS, KEEP_CLEAR,
};
use mw_world::{BlockDef, BlockId, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::terrain::{HeightSource, LayeredTerrain, SEA_LEVEL};
use mw_worldgen::{ChunkAccess, Palette, Slab, WorldGen};
use std::collections::{BTreeMap, BTreeSet};

struct FlatHeight(i64);

impl HeightSource for FlatHeight {
    fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
        self.0
    }
}

fn full_palette() -> (Registry, BlockPalette, WorldGen) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    for name in EXTRA_BLOCKS {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let wg = WorldGen::standard(2026, palette);
    (reg, bp, wg)
}

fn dummy_site(arch: HutArchetype, anchor: [i64; 3], biome: Biome) -> mw_sites::PlannedSite {
    let (hx, hz, by, ay) = arch.extents();
    mw_sites::PlannedSite {
        id: 0x1234_5678 + u64::from(arch as u16),
        tier: Tier::Outpost,
        cell: [0, 0],
        archetype: arch as u16,
        rank: mw_sites::Rank(Tier::Outpost as u8, std::cmp::Reverse(1), 0, 0),
        anchor,
        bounds: [
            [anchor[0] - hx, anchor[1] - by, anchor[2] - hz],
            [anchor[0] + hx, anchor[1] + ay, anchor[2] + hz],
        ],
        padded_xz: [
            anchor[0] - 20,
            anchor[2] - 20,
            anchor[0] + 20,
            anchor[2] + 20,
        ],
        metrics: mw_sites::SiteMetrics {
            min_h: anchor[1],
            max_h: anchor[1],
            mean_h: anchor[1],
            relief: 0,
            max_step: 0,
            water_permille: if arch == HutArchetype::StiltFishery {
                444
            } else {
                0
            },
            dominant_biome: biome,
            snow_risk: false,
            shoreline_dir: None,
        },
    }
}

fn ops_map(ops: &[mw_sites::ChunkOp]) -> BTreeMap<[i64; 3], BlockId> {
    let mut m = BTreeMap::new();
    for pass in Pass::ALL {
        for op in ops {
            if op.pass == pass {
                m.insert(op.world, op.block);
            }
        }
    }
    m
}

#[test]
fn all_six_archetypes_spawn_in_valid_biomes_across_seeds() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::with_spawn_and_overrides(Some([0, 0]), Vec::new());
    assert!(HUT_WEIGHTS.iter().all(|&w| w > 0));
    let mut seen = BTreeSet::new();
    for seed in [0i64, -17, 2026] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        let sites = sites_in_padded_rect(&ctx, -2048, -2048, 2048, 2048);
        for s in sites {
            if s.tier != Tier::Outpost {
                continue;
            }
            let arch = HutArchetype::from_u16(s.archetype).expect("valid hut archetype");
            assert!(
                arch.is_valid_for(&s.metrics),
                "seed={seed} {} 出现在非法生态 {:?}",
                arch.id(),
                s.metrics.dominant_biome
            );
            let b = s.metrics.dominant_biome;
            match arch {
                HutArchetype::TundraCellar => assert!(!matches!(b, Biome::RedSand | Biome::Scrub)),
                HutArchetype::WindcatcherCistern => {
                    assert!(!matches!(
                        b,
                        Biome::Tundra | Biome::SnowRidge | Biome::Taiga
                    ))
                }
                HutArchetype::StiltFishery => {
                    assert!(!matches!(
                        b,
                        Biome::Tundra | Biome::RedSand | Biome::SnowRidge
                    ))
                }
                HutArchetype::CanopyWatch => {
                    assert!(!matches!(
                        b,
                        Biome::RedSand | Biome::Tundra | Biome::GravelFlat
                    ))
                }
                HutArchetype::CharcoalKiln => {
                    assert!(!matches!(b, Biome::RedSand | Biome::SnowRidge))
                }
                HutArchetype::QuarryLeanto => {
                    assert!(!matches!(
                        b,
                        Biome::Wetland | Biome::Riverbank | Biome::Rainforest
                    ))
                }
            }
            let d2 = dist_sq_i128([0, 0], [s.anchor[0], s.anchor[2]]);
            assert!(
                d2 > i128::from(KEEP_CLEAR) * i128::from(KEEP_CLEAR),
                "seed={seed} 小屋侵入出生保护圈: d2={d2}"
            );
            seen.insert(arch);
        }
    }
    assert_eq!(seen.len(), 6, "6 类原型应全部覆盖，实际={seen:?}");
}

#[test]
fn hut_structures_adapt_to_terrain_and_remain_functional() {
    let (_reg, bp, _wg) = full_palette();
    let flat_land = FlatHeight(70);
    let water_bed = FlatHeight(SEA_LEVEL - 2);

    let fish = dummy_site(
        HutArchetype::StiltFishery,
        [100, SEA_LEVEL, 100],
        Biome::Riverbank,
    );
    let fm = ops_map(&build_hut_ops(1, &fish, HutArchetype::StiltFishery, &water_bed, &bp).ops);
    assert_eq!(fm.get(&[96, SEA_LEVEL - 3, 95]), Some(&bp.huts.silt));
    assert_eq!(
        fm.get(&[96, SEA_LEVEL - 2, 95]),
        Some(&bp.theme(Biome::Riverbank).pillar)
    );
    assert!(fm.values().any(|&b| b == bp.campfire));
    assert!(fm.values().any(|&b| b == bp.chest));
    assert!(fm.values().any(|&b| b == bp.huts.table));
    assert!(fm.values().any(|&b| b == bp.huts.lantern_hanging));

    let quarry = dummy_site(HutArchetype::QuarryLeanto, [200, 72, 200], Biome::Highland);
    let qm = ops_map(&build_hut_ops(2, &quarry, HutArchetype::QuarryLeanto, &flat_land, &bp).ops);
    assert_eq!(qm.get(&[196, 70, 197]), Some(&bp.cobble));
    assert_eq!(qm.get(&[196, 71, 197]), Some(&bp.cobble));
    assert!(qm.values().any(|&b| b == bp.workbench));
    assert!(qm.values().any(|&b| b == bp.furnace));
    assert!(qm
        .values()
        .any(|&b| b == bp.huts.ore_copper || b == bp.huts.ore_iron || b == bp.huts.ore_coal));

    let canopy = dummy_site(HutArchetype::CanopyWatch, [0, 70, 0], Biome::Redwood);
    let cm = ops_map(&build_hut_ops(3, &canopy, HutArchetype::CanopyWatch, &flat_land, &bp).ops);
    assert_eq!(cm.get(&[-1, 80, 0]), Some(&bp.huts.hatch));
    assert_eq!(cm.get(&[-1, 73, 0]), Some(&bp.air));
    assert_eq!(cm.get(&[-1, 74, 0]), Some(&bp.huts.ladder));
    assert!(cm.values().any(|&b| b == bp.huts.curtain));

    let tundra = dummy_site(HutArchetype::TundraCellar, [0, 70, 0], Biome::Tundra);
    let tm = ops_map(&build_hut_ops(4, &tundra, HutArchetype::TundraCellar, &flat_land, &bp).ops);
    assert_eq!(tm.get(&[0, 68, 0]), Some(&bp.campfire));
    assert_eq!(tm.get(&[0, 68, 4]), Some(&bp.huts.door_lower));
    assert_eq!(tm.get(&[0, 69, 4]), Some(&bp.huts.door_upper));
    for p in [[0, 68, 5], [0, 69, 5], [0, 68, 6], [1, 68, 6], [2, 68, 6]] {
        assert_eq!(tm.get(&p), Some(&bp.air), "L 型隧道 {:?} 必须可通行", p);
    }
    assert!(tm.values().any(|&b| b == bp.huts.frost_moss));

    let wind = dummy_site(
        HutArchetype::WindcatcherCistern,
        [16, 70, 16],
        Biome::RedSand,
    );
    let wm =
        ops_map(&build_hut_ops(5, &wind, HutArchetype::WindcatcherCistern, &flat_land, &bp).ops);
    assert_eq!(wm.get(&[16, 67, 16]), Some(&bp.huts.water));
    assert_eq!(wm.get(&[16, 80, 16]), Some(&bp.air));
    assert_eq!(wm.get(&[17, 80, 17]), Some(&bp.huts.sandstone));
    let mut slab = Slab::new(ChunkPos::new(1, 4, 1), mw_world::AIR);
    slab.set(16, 67, 16, bp.huts.water);
    apply_safety_to_chunk(
        &mut slab,
        &bp,
        wind.bounds,
        false,
        HutArchetype::WindcatcherCistern.allows_water(),
    );
    assert_eq!(
        mw_worldgen::ChunkAccess::get(&slab, 16, 67, 16),
        Some(bp.huts.water)
    );

    let kiln = dummy_site(HutArchetype::CharcoalKiln, [0, 70, 0], Biome::BirchForest);
    let km = ops_map(&build_hut_ops(6, &kiln, HutArchetype::CharcoalKiln, &flat_land, &bp).ops);
    assert!(km
        .values()
        .any(|&b| b == bp.huts.coal_block || b == bp.huts.log));
    assert!(km.values().any(|&b| b == bp.workbench));
    assert!(km.values().any(|&b| b == bp.furnace));
    assert!(km.values().any(|&b| b == bp.huts.casting_bed));
    assert!(km.values().any(|&b| b == bp.campfire));
}

#[test]
fn waymarkers_allowed_in_spawn_ring_and_chunk_order_is_invariant() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::with_spawn_and_overrides(Some([0, 0]), Vec::new());
    let mut found_in_ring = 0usize;
    for cz in -3..=3 {
        for cx in -3..=3 {
            if let Some(m) = waymarker_in_cell(2026, cx, cz, &height, &climate, &ex, &[]) {
                let d2 = dist_sq_i128([0, 0], [m.anchor[0], m.anchor[2]]);
                assert!(d2 > 16 * 16, "微点不应侵入出生核心");
                if d2 < i128::from(KEEP_CLEAR) * i128::from(KEEP_CLEAR) {
                    found_in_ring += 1;
                }
            }
        }
    }
    assert!(found_in_ring > 0, "出生保护圈内应能生成轻量微点");

    let make = || {
        let (_r, bp, mut wg) = full_palette();
        wg.insert_after("specialty", Box::new(SiteStage::new(bp, ex.clone())));
        wg
    };
    let coords: Vec<ChunkPos> = [-18, -1, 0, 12, 24]
        .into_iter()
        .flat_map(|cz| {
            [-20, -2, 0, 11, 22]
                .into_iter()
                .map(move |cx| ChunkPos::new(cx, 4, cz))
        })
        .collect();
    let mut rev = coords.clone();
    rev.reverse();
    let mut shuf = coords.clone();
    shuf.sort_by_key(|p| hash2(2026, 0xBEEF, i64::from(p.x), i64::from(p.z)));
    let run = |g: &WorldGen, list: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        list.iter()
            .map(|&p| ((p.x, p.y, p.z), digest(&g.chunk(p))))
            .collect()
    };
    let d1 = run(&make(), &coords);
    assert_eq!(d1, run(&make(), &rev));
    assert_eq!(d1, run(&make(), &shuf));
}
