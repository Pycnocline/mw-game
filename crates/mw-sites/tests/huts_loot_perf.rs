//! 小屋战利品纯表合法性与 Tier 3 命中区块性能预算测试。

use mw_sites::{
    hut_chest_loot, sites_in_padded_rect, BlockPalette, ExclusionSet, PlanCtx, SiteStage, Tier,
    CHEST_CANOPY_SUPPLY, CHEST_FISHERY_MAIN, CHEST_FISHERY_SUNKEN, CHEST_KILN_FUEL,
    CHEST_QUARRY_ORE, CHEST_TUNDRA_LARDER, CHEST_WINDCATCHER_WATER, EXTRA_BLOCKS, SITE_VERSION,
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
    for name in EXTRA_BLOCKS {
        if reg.lookup(name).is_none() {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
    }
    let bp = BlockPalette::from_lookup(&palette, |n| reg.lookup(n));
    let wg = WorldGen::standard(2026, palette);
    (reg, bp, wg)
}

#[test]
fn hut_loot_is_deterministic_and_uses_only_base_sandbox_items() {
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
            let after_colon = match rest.trim_start().strip_prefix(':') {
                Some(s) => s.trim_start(),
                None => continue,
            };
            if let Some(body) = after_colon.strip_prefix('"') {
                if let Some(end) = body.find('"') {
                    valid_keys.insert(body[..end].to_owned());
                    rest = &body[end + 1..];
                }
            }
        }
    }
    assert!(valid_keys.len() >= 100, "应读取到完整的底座物品清单");
    let tags = [
        CHEST_FISHERY_MAIN,
        CHEST_FISHERY_SUNKEN,
        CHEST_QUARRY_ORE,
        CHEST_CANOPY_SUPPLY,
        CHEST_TUNDRA_LARDER,
        CHEST_WINDCATCHER_WATER,
        CHEST_KILN_FUEL,
        0x9999,
    ];
    for tag in tags {
        let a = hut_chest_loot(2026, SITE_VERSION, 0xCAFE_BABE, tag);
        let b = hut_chest_loot(2026, SITE_VERSION, 0xCAFE_BABE, tag);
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
fn tier3_hit_chunk_generation_meets_perf_budget() {
    let (_reg, bp, wg) = full_palette();
    let ex = ExclusionSet::with_spawn_and_overrides(Some([0, 0]), Vec::new());
    let stage = SiteStage::new(bp, ex.clone());
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let hit_chunks: Vec<ChunkPos> = sites_in_padded_rect(&ctx, -2048, -2048, 2048, 2048)
        .into_iter()
        .filter(|s| s.tier == Tier::Outpost)
        .take(32)
        .map(|s| {
            ChunkPos::new(
                coord(s.anchor[0].div_euclid(16) as i32),
                coord(s.anchor[1].div_euclid(16) as i32),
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
        // 先预热该区块所属宏观区域，避免跨 2048 格采样抖动淘汰 MACRO_PER_GEN。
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
        "tier3 hit chunk perf: n={} med={med_us}us p99={p99_us}us",
        ns.len()
    );
    if cfg!(not(debug_assertions)) {
        assert!(med_us <= 400, "release 中位耗时超标: {med_us}us > 400us");
        assert!(p99_us <= 1500, "release p99 耗时超标: {p99_us}us > 1500us");
    }
}
