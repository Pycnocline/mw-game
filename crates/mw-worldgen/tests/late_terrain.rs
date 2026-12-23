//! 后期地形阶段：形体格数手算，生成结果对照规则与基线逐格核对。

use mw_world::{coord, BlockRegistry, Chunk, ChunkPos, Coord, Registry};
use mw_worldgen::climate::Biome;
use mw_worldgen::decor::Flora;
use mw_worldgen::late_landmarks::shape;
use mw_worldgen::late_terrain::depth_band;
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::world_terrain_generation_later::{DepthBand, Landmark};
use mw_worldgen::{LateBlocks, LateCaveStage, LateTerrainStage, Palette, WorldGen};
use std::collections::BTreeMap;

const NAMES: [&str; 17] = [
    "mud",
    "hardpan",
    "crag",
    "banded",
    "cattail",
    "kelp",
    "leaf_pile",
    "lily",
    "weed",
    "stalagmite",
    "stalactite",
    "moss",
    "mushroom",
    "crystal",
    "boulder",
    "spire",
    "arch",
];

/// 基线世界与加了后期阶段的世界，共用同一份调色板。
fn worlds(
    seed: i64,
) -> (
    WorldGen,
    WorldGen,
    BTreeMap<&'static str, mw_world::BlockId>,
) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let mut ids = BTreeMap::new();
    for n in NAMES {
        let id = reg
            .register(mw_world::BlockDef::solid(&format!("test:{n}"), 0))
            .unwrap();
        ids.insert(n, id);
    }
    let b = LateBlocks {
        mud: ids["mud"],
        hardpan: ids["hardpan"],
        crag: ids["crag"],
        banded: ids["banded"],
        cattail: ids["cattail"],
        kelp: ids["kelp"],
        leaf_pile: ids["leaf_pile"],
        water_lily: ids["lily"],
        water_weed: ids["weed"],
        stalagmite: ids["stalagmite"],
        stalactite: ids["stalactite"],
        cave_moss: ids["moss"],
        glow_mushroom: ids["mushroom"],
        cave_crystal: ids["crystal"],
        boulder: ids["boulder"],
        spire: ids["spire"],
        arch: ids["arch"],
    };
    let base = WorldGen::standard(seed, palette.clone());
    let mut late = WorldGen::standard(seed, palette);
    late.insert_after("lava", Box::new(LateCaveStage::new(b)));
    late.insert_after("cave-flora", Box::new(LateTerrainStage::new(b)));
    assert!(reg.lookup("test:mud").is_some());
    (base, late, ids)
}

/// 每个区块与基线的差异格：(世界坐标, 基线方块, 新方块)。
fn diffs(seed: i64, span: i32, cys: std::ops::Range<i32>) -> Vec<((i64, i64, i64), u32, u32)> {
    let (base, late, _) = worlds(seed);
    let mut out = Vec::new();
    for cy in cys {
        for cz in -span..span {
            for cx in -span..span {
                let pos = ChunkPos::new(coord(cx), coord(cy), coord(cz));
                let (a, b): (Chunk, Chunk) = (base.chunk(pos), late.chunk(pos));
                for (lp, id) in b.iter() {
                    let was = a.get(lp);
                    if was != id {
                        let o = pos.origin();
                        let at = (
                            i64::from(o.x) + i64::from(lp.x),
                            i64::from(o.y) + i64::from(lp.y),
                            i64::from(o.z) + i64::from(lp.z),
                        );
                        out.push((at, was.0, id.0));
                    }
                }
            }
        }
    }
    out
}

#[test]
fn landmark_shapes_have_hand_counted_cells() {
    // 石拱：两根 4 格高的柱子（8 格）加 5 格横梁；两个朝向格数相同。
    assert_eq!(shape(Landmark::Arch, 0).len(), 13);
    assert_eq!(shape(Landmark::Arch, 1).len(), 13);
    // 石针高 6 时：中柱 6 格，下半（1..=3 层）每层再有 4 个邻格，共 6 + 12 = 18。
    assert_eq!(shape(Landmark::Spire, 0).len(), 18);
    // 石针高 9 时：中柱 9 格，下半 1..=4 层各 4 个邻格，共 9 + 16 = 25。
    assert_eq!(shape(Landmark::Spire, 3).len(), 25);
    // 巨石：第 1 层 21 格（5×5 去掉四角 4 格），第 2 层 13 格（再去掉 8 个 (±2,±1) 型格），第 3 层 5 格（十字）。
    assert_eq!(shape(Landmark::Boulder, 0).len(), 39);
    assert!(shape(Landmark::Boulder, 0).iter().all(|c| c.1 >= 1));
}

#[test]
fn depth_bands_split_at_sixteen_and_forty() {
    assert_eq!(depth_band(0), DepthBand::Shallow);
    assert_eq!(depth_band(15), DepthBand::Shallow);
    assert_eq!(depth_band(16), DepthBand::Mid);
    assert_eq!(depth_band(39), DepthBand::Mid);
    assert_eq!(depth_band(40), DepthBand::Deep);
}

#[test]
fn stage_only_adds_late_blocks_and_is_repeatable() {
    let (_, late, ids) = worlds(3);
    let late_ids: Vec<u32> = ids.values().map(|b| b.0).collect();
    let d = diffs(3, 6, 0..6);
    assert!(!d.is_empty());
    // 其余差异只有一种：石柱与光源先占了格，洞穴植物让位，该格由植物变成空气（0）或被后期方块占住。
    // 另一种：后期方块占了沙下面的空气格，支撑阶段就不必把沙换成砂岩。
    let id = |g: &WorldGen, n: fn(&Palette) -> mw_world::BlockId| n(&g.palette).0;
    let (base, _, _) = worlds(3);
    let sand = id(&base, |p| p.sand);
    let sandstone = id(&base, |p| p.decor.sandstone);
    assert!(d.iter().all(|(_, was, now)| late_ids.contains(now)
        || *now == 0
        || (*was == sandstone && *now == sand)));
    for c in [ChunkPos::new(1, 3, -2), ChunkPos::new(-4, 1, 5)] {
        assert_eq!(late.chunk(c), late.chunk(c));
    }
}

#[test]
fn cave_columns_come_in_pairs_and_stand_on_rock() {
    let (_, _, ids) = worlds(1);
    let (mite, tite) = (ids["stalagmite"].0, ids["stalactite"].0);
    let (mut mites, mut tites) = (0u32, 0u32);
    for seed in 1..=3 {
        let d = diffs(seed, 5, 0..10);
        mites += d.iter().filter(|e| e.2 == mite).count() as u32;
        tites += d.iter().filter(|e| e.2 == tite).count() as u32;
        // 石柱只占空气格；基线里同一格可能长着洞穴植物（后期阶段先占，植物让位）。
        let (base, _, _) = worlds(seed);
        let flora = [Flora::ShroomPale, Flora::GlowFern, Flora::SporeBulb]
            .map(|f| base.palette.decor.flora(f).0);
        assert!(d
            .iter()
            .filter(|e| e.2 == mite || e.2 == tite)
            .all(|e| e.1 == 0 || flora.contains(&e.1)));
    }
    assert!(mites > 0, "没有立柱");
    assert!(
        mw_worldgen::late_caves::paired(mites, tites),
        "{mites} 对 {tites}"
    );
}

#[test]
fn mud_is_low_wetland_and_banded_rock_is_mid_depth() {
    let (_, late, ids) = worlds(7);
    let (mud, banded) = (ids["mud"].0, ids["banded"].0);
    let ctx = late.ctx();
    let (mut muds, mut bands) = (0, 0);
    for seed in [7, 11, 19] {
        let (_, w, _) = worlds(seed);
        let c = w.ctx();
        for (at, _, now) in diffs(seed, 10, 2..5) {
            let h = c.height.surface(seed, at.0, at.2);
            if now == mud {
                muds += 1;
                assert_eq!(c.climate.biome(seed, at.0, at.2), Biome::Wetland);
                assert!((SEA_LEVEL - 1..=SEA_LEVEL + 3).contains(&h) && at.1 == h);
            }
            if now == banded {
                bands += 1;
                assert!((16..40).contains(&(h - at.1)), "深度 {}", h - at.1);
            }
        }
    }
    let _ = ctx;
    assert!(muds > 0 && bands > 0, "泥浆 {muds}，条带岩 {bands}");
}

#[test]
fn water_plants_follow_their_depth_rules() {
    let (mut lilies, mut weeds, mut kelps) = (0, 0, 0);
    for seed in [2, 5, 9] {
        let (base, _, ids) = worlds(seed);
        let c = base.ctx();
        for (at, was, now) in diffs(seed, 8, 3..5) {
            let depth = SEA_LEVEL - c.height.surface(seed, at.0, at.2);
            if now == ids["lily"].0 {
                lilies += 1;
                assert!((1..=2).contains(&depth) && at.1 == SEA_LEVEL + 1 && was == 0);
            } else if now == ids["weed"].0 {
                weeds += 1;
                assert!((1..=3).contains(&depth) && was == base.palette.water.0);
            } else if now == ids["kelp"].0 {
                kelps += 1;
                assert!(depth >= 3 && was == base.palette.water.0);
            } else if now == ids["boulder"].0 || now == ids["spire"].0 || now == ids["arch"].0 {
                assert!(at.1 > SEA_LEVEL && was == 0);
            }
        }
    }
    assert!(
        lilies > 0 && weeds > 0 && kelps > 0,
        "{lilies} {weeds} {kelps}"
    );
}

/// 找一个真实锚点，把它周围的区块都生成出来，形体里每一格要么是地标岩、要么被别的东西先占了；
/// 且跨区块边界的格也在。
#[test]
fn a_landmark_is_whole_across_chunk_borders() {
    use mw_worldgen::late_landmarks::anchor;
    let found = (1..=12)
        .flat_map(|seed| (-8..8).flat_map(move |cz| (-8..8).map(move |cx| (seed, cx, cz))))
        .find_map(|(seed, cx, cz)| {
            let (_, late, _) = worlds(seed);
            anchor(&late.ctx(), cx, cz).map(|a| (seed, a))
        })
        .expect("十二个种子里没有一处台地或峡谷");
    let (seed, a) = found;
    let (_, late, ids) = worlds(seed);
    let id = match a.kind {
        Landmark::Boulder => ids["boulder"],
        Landmark::Spire => ids["spire"],
        Landmark::Arch => ids["arch"],
    };
    let mut present = 0;
    let cells = shape(a.kind, a.roll);
    for (dx, dy, dz) in &cells {
        let (x, y, z) = (a.x + dx, a.ground + dy, a.z + dz);
        let p = mw_world::BlockPos::new(x as Coord, y as Coord, z as Coord);
        let local = late.ctx().height.surface(seed, x, z);
        // 埋在地里的格不放；其余格都应是地标岩。
        if y <= local || late.chunk(p.chunk()).get(p.local()) == id {
            present += 1;
        }
    }
    // 形体里只有被树等先占了的格会缺；台地上的树极少，至少九成在。
    assert!(present * 10 >= cells.len() * 9, "{present}/{}", cells.len());
}
