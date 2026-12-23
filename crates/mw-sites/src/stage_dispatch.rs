//! `SiteStage` 站点命中分发与空区块路网/微点栅格化辅助。

use crate::foundation::footprint_relief;
use crate::huts::waymarker::{build_waymarker_ops, waymarker_in_cell, WAYMARKER_CELL};
use crate::huts::{build_hut_ops, hut_age_profile, HutArchetype};
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::plan::{ExclusionSet, Tier};
use crate::roads::{apply_roads_in_chunk, ConnectorPlan};
use crate::settlement::build_settlement_ops;
use crate::sieve::PlannedSite;
use crate::towers::{build_tower_ops, tower_age_profile, TowerArchetype};
use crate::weather::{apply_safety_to_chunk, weather_ops, WeatherCtx};
use mw_worldgen::access::SIZE;
use mw_worldgen::{ChunkAccess, GenCtx};

pub(crate) fn apply_empty_chunk(
    ctx: &GenCtx<'_>,
    palette: &BlockPalette,
    exclusions: &ExclusionSet,
    region_sites: &[PlannedSite],
    roads: &[ConnectorPlan],
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let in_chunk = |w: [i64; 3]| {
        (ox..ox + SIZE).contains(&w[0])
            && (oy..oy + SIZE).contains(&w[1])
            && (oz..oz + SIZE).contains(&w[2])
    };
    if !roads.is_empty() {
        apply_roads_in_chunk(ctx.seed, roads, ctx.height, palette, chunk);
    }
    let wx0 = (ox - 3).div_euclid(WAYMARKER_CELL);
    let wx1 = (ox + SIZE + 2).div_euclid(WAYMARKER_CELL);
    let wz0 = (oz - 3).div_euclid(WAYMARKER_CELL);
    let wz1 = (oz + SIZE + 2).div_euclid(WAYMARKER_CELL);
    for cz in wz0..=wz1 {
        for cx in wx0..=wx1 {
            if let Some(m) = waymarker_in_cell(
                ctx.seed,
                cx,
                cz,
                ctx.height,
                ctx.climate,
                exclusions,
                region_sites,
            ) {
                if m.anchor[1] + 3 >= oy && m.anchor[1] < oy + SIZE {
                    for op in build_waymarker_ops(m, palette) {
                        if in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn try_apply_special_site(
    ctx: &GenCtx<'_>,
    site: &PlannedSite,
    palette: &BlockPalette,
    chunk: &mut dyn ChunkAccess,
) -> bool {
    let (ox, oy, oz) = chunk.origin();
    let in_chunk = |w: [i64; 3]| {
        (ox..ox + SIZE).contains(&w[0])
            && (oy..oy + SIZE).contains(&w[1])
            && (oz..oz + SIZE).contains(&w[2])
    };
    let [bmin, bmax] = site.bounds;
    if site.tier == Tier::Village {
        if bmin[1] < oy + SIZE && bmax[1] >= oy {
            for op in build_settlement_ops(ctx.seed, site, ctx.height, palette) {
                if in_chunk(op.world) {
                    chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                }
            }
            apply_safety_to_chunk(chunk, palette, site.bounds, false, false);
        }
        return true;
    }
    if site.tier == Tier::Outpost {
        if let Some(arch) = HutArchetype::from_u16(site.archetype) {
            if bmin[1] < oy + SIZE && bmax[1] >= oy {
                let hut = build_hut_ops(ctx.seed, site, arch, ctx.height, palette);
                let wctx = WeatherCtx {
                    seed: ctx.seed,
                    age: hut_age_profile(site.id),
                    biome: site.metrics.dominant_biome,
                    underground: false,
                    protected: &hut.protected,
                    fire_sources: &hut.fires,
                };
                let mut wops = weather_ops(&wctx, &hut.ops, palette);
                wops.retain(|op| !hut.protected.contains(&op.world) && in_chunk(op.world));
                for pass in Pass::ALL {
                    for op in hut.ops.iter().chain(wops.iter()) {
                        if op.pass == pass && in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
                apply_safety_to_chunk(chunk, palette, site.bounds, false, arch.allows_water());
            }
            return true;
        }
    }
    if site.tier == Tier::Tower {
        if let Some(arch) = TowerArchetype::from_u16(site.archetype) {
            let (min_h, _, _, _) =
                footprint_relief(ctx.seed, ctx.height, bmin[0], bmin[2], bmax[0], bmax[2]);
            let eff_min_y = min_h.saturating_sub(2).max(1).min(bmin[1]);
            if eff_min_y < oy + SIZE && bmax[1] >= oy {
                let tw = build_tower_ops(ctx.seed, site, arch, ctx.height, palette);
                let wctx = WeatherCtx {
                    seed: ctx.seed,
                    age: tower_age_profile(site.id),
                    biome: site.metrics.dominant_biome,
                    underground: false,
                    protected: &tw.protected,
                    fire_sources: &tw.fires,
                };
                let mut wops = weather_ops(&wctx, &tw.ops, palette);
                wops.retain(|op| !tw.protected.contains(&op.world) && in_chunk(op.world));
                for pass in Pass::ALL {
                    for op in tw.ops.iter().chain(wops.iter()) {
                        if op.pass == pass && in_chunk(op.world) {
                            chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                        }
                    }
                }
                apply_safety_to_chunk(chunk, palette, site.bounds, false, arch.allows_water());
            }
            return true;
        }
    }
    false
}
