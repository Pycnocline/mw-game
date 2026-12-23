//! 性能预算验证：空区块早退路径与首次区域规划耗时。

use mw_sites::{BlockPalette, ExclusionSet, SiteStage, REGION_SIZE};
use mw_world::{BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{GenCtx, Palette, Slab, Stage, WorldGen};
use std::time::Instant;

fn percentile(samples: &mut [u128], num: usize, den: usize) -> u128 {
    samples.sort_unstable();
    let idx = (samples.len().saturating_sub(1)) * num / den;
    samples[idx]
}

#[test]
fn empty_chunk_early_out_and_first_region_plan_meet_budget() {
    let mut reg = Registry::new();
    let palette = Palette::register(&mut reg).unwrap();
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let stage = SiteStage::new(bp, ExclusionSet::empty());
    let wg = WorldGen::standard(2026, palette);
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };

    // 首次区域规划耗时（冷缓存）。
    let mut first_plan_ns = Vec::new();
    for rx in 0..8i64 {
        stage.clear_cache();
        let mut slab = Slab::new(
            ChunkPos::new((rx * REGION_SIZE / 16) as Coord, 12, 0),
            mw_world::AIR,
        );
        let t0 = Instant::now();
        stage.apply(&ctx, &mut slab);
        first_plan_ns.push(t0.elapsed().as_nanos());
    }
    let plan_med_us = percentile(&mut first_plan_ns.clone(), 1, 2) / 1000;
    let plan_p99_us = percentile(&mut first_plan_ns, 99, 100) / 1000;

    // 空区块早退路径（暖缓存，高空无站点）。
    let mut slab = Slab::new(ChunkPos::new(0, 14, 0), mw_world::AIR);
    stage.apply(&ctx, &mut slab);
    let mut early_ns = Vec::with_capacity(500);
    for _ in 0..500 {
        let t0 = Instant::now();
        stage.apply(&ctx, &mut slab);
        early_ns.push(t0.elapsed().as_nanos());
    }
    let early_med_ns = percentile(&mut early_ns.clone(), 1, 2);
    let early_p99_ns = percentile(&mut early_ns, 99, 100);

    eprintln!(
        "mw-sites perf: early_out med={early_med_ns}ns p99={early_p99_ns}ns | first_region med={plan_med_us}us p99={plan_p99_us}us"
    );

    if cfg!(not(debug_assertions)) {
        assert!(
            early_med_ns <= 5_000,
            "release 空区块早退中位耗时超标: {early_med_ns}ns > 5000ns"
        );
        assert!(
            plan_med_us <= 2_000,
            "release 首次区域规划中位耗时超标: {plan_med_us}us > 2000us"
        );
    } else {
        assert!(
            early_med_ns <= 100_000,
            "debug 早退异常慢: {early_med_ns}ns"
        );
        assert!(plan_med_us <= 50_000, "debug 规划异常慢: {plan_med_us}us");
    }
}
