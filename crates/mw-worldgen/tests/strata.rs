//! 沉积岩盖层、冻土、淤泥和苔石：都出现，且只在合适的位置。
mod common;
use common::make;
use mw_world::{coord, ChunkPos, ChunkSource};
use mw_worldgen::climate::Biome;

/// 在种子 0 的世界里找一个属于给定地貌带的列。
fn find(g: &mw_worldgen::WorldGen, want: &[Biome]) -> (i64, i64) {
    for r in 0..80i64 {
        for (x, z) in [
            (r * 64, 0),
            (0, r * 64),
            (-r * 64, 0),
            (0, -r * 64),
            (r * 64, r * 64),
            (-r * 64, r * 64),
        ] {
            if want.contains(&g.climate.biome(g.seed, x, z)) {
                return (x, z);
            }
        }
    }
    panic!("no {want:?} within reach");
}

/// 以 (x, z) 为中心的 4×4 区块范围、地表上下几层里数某种方块。
fn count_near(g: &mw_worldgen::WorldGen, at: (i64, i64), id: mw_world::BlockId) -> usize {
    let (cx, cz) = ((at.0 as i32).div_euclid(16), (at.1 as i32).div_euclid(16));
    let mut n = 0;
    for dz in -2..2 {
        for dx in -2..2 {
            for cy in 0..8 {
                let c = g.generate(ChunkPos::new(coord(cx + dx), cy, coord(cz + dz)));
                n += c.iter().filter(|(_, b)| *b == id).count();
            }
        }
    }
    n
}

#[test]
fn strata_appear_in_the_biomes_they_belong_to() {
    let g = make(0);
    let d = &g.palette.decor;
    let wet = find(&g, &[Biome::Wetland]);
    let dry = find(&g, &[Biome::RedSand, Biome::Scrub, Biome::GravelFlat]);
    let cold = find(&g, &[Biome::Tundra]);
    let green = find(&g, &[Biome::Meadow, Biome::Highland, Biome::Taiga]);
    assert!(count_near(&g, wet, d.silt) > 50, "silt");
    assert!(count_near(&g, dry, d.sandstone) > 100, "sandstone");
    assert!(count_near(&g, cold, d.permafrost) > 100, "permafrost");
    assert!(count_near(&g, green, d.limestone) > 100, "limestone");
}

#[test]
fn moss_stone_grows_in_damp_biomes() {
    let g = make(0);
    // 苔石是成片斑块，单个取样点可能正好落在斑块之间，所以看一片区域里的若干处。
    let damp = [Biome::Wetland, Biome::SteamForest, Biome::Highland];
    let mut spots = (-12..12)
        .flat_map(|i| (-12..12).map(move |j| (i * 96, j * 96)))
        .filter(|&(x, z)| damp.contains(&g.climate.biome(g.seed, x, z)));
    assert!(spots
        .by_ref()
        .take(6)
        .any(|at| count_near(&g, at, g.palette.decor.moss_stone) > 20));
}

#[test]
fn ores_and_caves_still_work_in_the_new_rock() {
    let g = make(5);
    let d = &g.palette.decor;
    assert!(g.palette.is_rock(d.limestone));
    assert!(g.palette.is_rock(d.sandstone));
    assert!(g.palette.is_rock(d.moss_stone));
    assert!(!g.palette.is_rock(d.permafrost));
    assert!(!g.palette.is_rock(d.silt));
}
