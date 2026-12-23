//! 高塔战利品纯表合法性与 Tier 1B 命中区块性能预算测试。

use mw_sites::{
    sites_in_padded_rect, tower_chest_loot, BlockPalette, ExclusionSet, PlanCtx, SiteStage, Tier,
    CHEST_BEACON_SUPPLY, CHEST_GEOTHERMAL_CACHE, CHEST_OBS_ARCHIVE, CHEST_SKYWATCH_TOP_A,
    CHEST_SKYWATCH_TOP_B, CHEST_VIADUCT_HANGING, EXTRA_BLOCKS, SITE_VERSION, TOWER_EXTRA_BLOCKS,
};
use mw_world::{coord, BlockDef, BlockRegistry, ChunkPos, Registry};
use mw_worldgen::climate::LatticeClimate;
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::{Palette, Slab, Stage, WorldGen};
use std::collections::BTreeSet;
use std::time::Instant;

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
fn tower_loot_uses_only_base_sandbox_items() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-sandbox/data/themes");
    let mut valid_keys = BTreeSet::new();
    for entry in std::fs::read_dir(dir).expect("read sandbox themes") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let mut rest = text.as_str();
        while let Some(idx) = rest.find("\"key\"") {
            rest = &rest[idx + 5..];
            let Some(after) = rest.trim_start().strip_prefix(':') else {
                continue;
            };
            let after = after.trim_start();
            if let Some(body) = after.strip_prefix('"') {
                if let Some(end) = body.find('"') {
                    valid_keys.insert(body[..end].to_owned());
                    rest = &body[end + 1..];
                }
            }
        }
    }
    assert!(valid_keys.len() >= 100, "应读取到完整的底座物品清单");
    for tag in [
        CHEST_BEACON_SUPPLY,
        CHEST_OBS_ARCHIVE,
        CHEST_VIADUCT_HANGING,
        CHEST_GEOTHERMAL_CACHE,
        CHEST_SKYWATCH_TOP_A,
        CHEST_SKYWATCH_TOP_B,
        0x1FF,
    ] {
        let a = tower_chest_loot(2026, SITE_VERSION, 0xDEAD_BEEF, tag);
        let b = tower_chest_loot(2026, SITE_VERSION, 0xDEAD_BEEF, tag);
        assert_eq!(a, b);
        assert!(!a.is_empty());
        for entry in a {
            assert!(
                valid_keys.contains(entry.item),
                "tag=0x{tag:x} 包含非法底座物品键 {}",
                entry.item
            );
            assert!(entry.count > 0);
        }
    }
}

#[test]
fn tier1b_hit_chunk_generation_meets_perf_budget() {
    let (_reg, bp, wg) = full_palette();
    let ex = ExclusionSet::empty();
    let stage = SiteStage::new(bp, ex.clone());
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let hit_chunks: Vec<ChunkPos> = sites_in_padded_rect(&ctx, -4000, -4000, 4000, 4000)
        .into_iter()
        .filter(|s| s.tier == Tier::Tower)
        .take(32)
        .map(|s| {
            ChunkPos::new(
                coord(s.anchor[0].div_euclid(16) as i32),
                coord((s.anchor[1] + 8).div_euclid(16) as i32),
                coord(s.anchor[2].div_euclid(16) as i32),
            )
        })
        .collect();
    assert!(!hit_chunks.is_empty());
    let gctx = mw_worldgen::GenCtx {
        seed: 2026,
        palette: &wg.palette,
        height: &height,
        climate: &climate,
        deposits: &*wg.deposits,
    };
    let mut ns = Vec::with_capacity(hit_chunks.len());
    for &p in &hit_chunks {
        let mut warm = Slab::new(p, mw_world::AIR);
        stage.apply(&gctx, &mut warm);
        let mut s = Slab::new(p, mw_world::AIR);
        let t0 = Instant::now();
        stage.apply(&gctx, &mut s);
        ns.push(t0.elapsed().as_nanos());
    }
    ns.sort_unstable();
    let med_us = ns[ns.len() / 2] / 1000;
    let p99_us = ns[(ns.len() - 1) * 99 / 100] / 1000;
    eprintln!(
        "tier1b hit chunk perf: n={} med={med_us}us p99={p99_us}us",
        ns.len()
    );
    if cfg!(not(debug_assertions)) {
        assert!(med_us <= 800, "release 中位耗时超标: {med_us}us > 800us");
        assert!(p99_us <= 2500, "release p99 耗时超标: {p99_us}us > 2500us");
    }
}
