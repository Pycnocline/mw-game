//! 顺序无关、多线程一致性与缓存纯度测试。

use mw_sites::{
    dress_frontier_with, BlockPalette, ExclusionSet, SiteCache, SiteStage, COMPILED_PER_GEN,
    FRONTIER_PRESET, MACRO_PER_GEN,
};
use mw_world::{BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::digest;
use mw_worldgen::hash::hash2;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{Palette, WorldGen};
use std::collections::BTreeMap;
use std::sync::Arc;

fn make_gen(seed: i64) -> (WorldGen, Arc<SiteCache>) {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let cache = Arc::new(SiteCache::new());
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let mut gen = WorldGen::standard(seed, palette);
    gen.insert_after(
        "specialty",
        Box::new(SiteStage::with_cache(
            bp,
            ExclusionSet::empty(),
            Arc::clone(&cache),
        )),
    );
    (gen, cache)
}

fn mixed_positions() -> Vec<ChunkPos> {
    let mut out = Vec::new();
    // 覆盖负象限、跨原点与正象限，包含地表与地下高度层。
    for &cz in &[-33, -17, -1, 0, 1, 15, 32] {
        for &cx in &[-34, -16, -1, 0, 1, 16, 33] {
            for &cy in &[3, 4, 5] {
                out.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    out
}

fn run_batch(gen: &WorldGen, list: &[ChunkPos]) -> BTreeMap<(Coord, Coord, Coord), u64> {
    list.iter()
        .map(|&p| ((p.x, p.y, p.z), digest(&gen.chunk(p))))
        .collect()
}

#[test]
fn frontier_stage_order_is_specialty_sites_support() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let base = WorldGen::standard(7, palette.clone());
    let base_names = base.stage_names();
    assert!(!base_names.contains(&"sites"));

    let gen = dress_frontier_with(base, FRONTIER_PRESET, ExclusionSet::empty(), |n| {
        reg.lookup(n)
    });
    let names = gen.stage_names();
    let spec_idx = names.iter().position(|&n| n == "specialty").unwrap();
    let sites_idx = names.iter().position(|&n| n == "sites").unwrap();
    let sup_idx = names.iter().position(|&n| n == "support").unwrap();
    assert_eq!(sites_idx, spec_idx + 1);
    assert_eq!(sup_idx, sites_idx + 1);
    assert!(!names.contains(&"hamlets"));
}

#[test]
fn chunk_order_and_multithread_digests_match_bit_for_bit() {
    let seed = -17;
    let forward = mixed_positions();
    let mut reverse = forward.clone();
    reverse.reverse();
    let mut shuffled = forward.clone();
    shuffled.sort_by_key(|p| {
        hash2(
            seed,
            0xCAFE,
            i64::from(p.x) * 97 + i64::from(p.y),
            i64::from(p.z),
        )
    });

    let (g1, _) = make_gen(seed);
    let d_fwd = run_batch(&g1, &forward);
    let (g2, _) = make_gen(seed);
    let d_rev = run_batch(&g2, &reverse);
    let (g3, _) = make_gen(seed);
    let d_shuf = run_batch(&g3, &shuffled);
    assert_eq!(d_fwd, d_rev, "逆序摘要不一致");
    assert_eq!(d_fwd, d_shuf, "随机置换摘要不一致");

    let (g_par, _) = make_gen(seed);
    let g_par = Arc::new(g_par);
    let mut handles = Vec::new();
    let chunk_size = shuffled.len().div_ceil(4);
    for slice in shuffled.chunks(chunk_size) {
        let g = Arc::clone(&g_par);
        let items = slice.to_vec();
        handles.push(std::thread::spawn(move || {
            items
                .into_iter()
                .map(|p| ((p.x, p.y, p.z), digest(&g.chunk(p))))
                .collect::<Vec<_>>()
        }));
    }
    let mut d_par = BTreeMap::new();
    for h in handles {
        for (k, v) in h.join().unwrap() {
            d_par.insert(k, v);
        }
    }
    assert_eq!(d_fwd, d_par, "多线程摘要不一致");
}

#[test]
fn cache_purity_matches_cleared_runs() {
    let seed = 2026;
    let positions = mixed_positions();
    let (g_warm, cache_warm) = make_gen(seed);
    let warm = run_batch(&g_warm, &positions);
    assert!(cache_warm.macro_len() > 0);
    assert!(cache_warm.macro_len() <= 2 * MACRO_PER_GEN);
    assert!(cache_warm.compiled_len() <= 2 * COMPILED_PER_GEN);

    let (g_cold, cache_cold) = make_gen(seed);
    let mut cold = BTreeMap::new();
    for &p in &positions {
        cache_cold.clear();
        cold.insert((p.x, p.y, p.z), digest(&g_cold.chunk(p)));
    }
    assert_eq!(warm, cold, "满缓存与逐次清空摘要不一致");
}

#[test]
fn cache_capacity_stays_bounded_across_two_generations() {
    let cache = SiteCache::new();
    for i in 0..(MACRO_PER_GEN * 4) as i64 {
        cache.region(1, i, 0, || mw_sites::RegionPlan { sites: Vec::new() });
    }
    assert!(cache.macro_len() <= 2 * MACRO_PER_GEN);
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let found = mw_sites::sites_in_rect(0, &height, &climate, &ex, [-512, -512, 512, 512], 4);
    assert!(!found.is_empty(), "应能在测试区域内找到至少一个站点");
    for i in 0..(COMPILED_PER_GEN * 3) as u64 {
        cache.compiled(1, i, || mw_sites::CompiledSite {
            id: i,
            tier: mw_sites::Tier::Outpost,
            buckets: BTreeMap::new(),
        });
    }
    assert!(cache.compiled_len() <= 2 * COMPILED_PER_GEN);
    cache.clear();
    assert_eq!(cache.macro_len(), 0);
    assert_eq!(cache.compiled_len(), 0);
}
