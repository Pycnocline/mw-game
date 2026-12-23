//! `SiteStage`：实现 `mw_worldgen::Stage` 的区块顺序无关微观栅格化阶段。
//!
//! 在 `"frontier"` 预设中插入 `specialty` 之后、`support` 之前：
//! `trees → fluid-markers → decor → cave-flora → specialty → sites → support`。

use crate::cache::{RegionPlan, SiteCache, REGION_SIZE};
use crate::foundation::{build_foundation_ops, footprint_relief, FoundationPolicy};
use crate::grammar::compile_all_pieces;
use crate::ir::{smoke_pieces, Pass};
use crate::palette::BlockPalette;
use crate::plan::{ExclusionSet, Tier};
use crate::roads::{apply_roads_in_chunk, plan_roads_in_rect, ConnectorPlan};
use crate::sieve::{sites_in_padded_rect, PlanCtx};
use crate::stage_dispatch::{apply_empty_chunk, try_apply_special_site};
use crate::water_adapt::NAVIGABLE_SOFFIT_Y;
use crate::weather::{apply_safety_to_chunk, weather_ops, AgeProfile, WeatherCtx};
use mw_worldgen::access::SIZE;
use mw_worldgen::{ChunkAccess, GenCtx, Stage};
use std::collections::BTreeSet;
use std::sync::Arc;

/// 世界结构生成阶段（名称固定为 `"sites"`）。
pub struct SiteStage {
    palette: BlockPalette,
    exclusions: ExclusionSet,
    cache: Arc<SiteCache>,
}

impl SiteStage {
    /// 以宿主调色板与只读排除集构造新的 [`SiteStage`]。
    pub fn new(palette: BlockPalette, exclusions: ExclusionSet) -> Self {
        Self {
            palette,
            exclusions,
            cache: Arc::new(SiteCache::new()),
        }
    }

    /// 以共享 [`SiteCache`] 构造（方便外部观测或清空缓存）。
    pub fn with_cache(
        palette: BlockPalette,
        exclusions: ExclusionSet,
        cache: Arc<SiteCache>,
    ) -> Self {
        Self {
            palette,
            exclusions,
            cache,
        }
    }

    /// 清空内部双代缓存（不影响最终生成结果）。
    pub fn clear_cache(&self) {
        self.cache.clear();
    }

    /// 读取内部缓存句柄（用于测试验证缓存纯度与容量上限）。
    pub fn cache(&self) -> &Arc<SiteCache> {
        &self.cache
    }

    fn region_plan(&self, ctx: &GenCtx<'_>, rx: i64, rz: i64) -> Arc<RegionPlan> {
        self.cache.region(ctx.seed, rx, rz, || {
            let (min_x, min_z) = (rx * REGION_SIZE, rz * REGION_SIZE);
            let pctx = PlanCtx {
                seed: ctx.seed,
                height: ctx.height,
                climate: ctx.climate,
                exclusions: &self.exclusions,
            };
            let sites = sites_in_padded_rect(
                &pctx,
                min_x,
                min_z,
                min_x + REGION_SIZE - 1,
                min_z + REGION_SIZE - 1,
            )
            .into_iter()
            .filter(|s| {
                s.overlaps_rect_xz(
                    min_x,
                    min_z,
                    min_x + REGION_SIZE - 1,
                    min_z + REGION_SIZE - 1,
                )
            })
            .collect();
            RegionPlan { sites }
        })
    }

    fn region_roads(&self, ctx: &GenCtx<'_>, rx: i64, rz: i64) -> Arc<Vec<ConnectorPlan>> {
        self.cache.roads(ctx.seed, rx, rz, || {
            let (min_x, min_z) = (rx * REGION_SIZE, rz * REGION_SIZE);
            let pctx = PlanCtx {
                seed: ctx.seed,
                height: ctx.height,
                climate: ctx.climate,
                exclusions: &self.exclusions,
            };
            plan_roads_in_rect(
                ctx.seed,
                ctx.height,
                ctx.climate,
                &pctx,
                min_x,
                min_z,
                min_x + REGION_SIZE - 1,
                min_z + REGION_SIZE - 1,
                false,
            )
        })
    }
}

impl Stage for SiteStage {
    fn name(&self) -> &'static str {
        "sites"
    }

    fn apply(&self, ctx: &GenCtx<'_>, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let rx = ox.div_euclid(REGION_SIZE);
        let rz = oz.div_euclid(REGION_SIZE);
        let region = self.region_plan(ctx, rx, rz);
        let hits: Vec<_> = region
            .sites
            .iter()
            .filter(|s| s.overlaps_chunk_xz(ox, oz))
            .collect();
        let in_chunk = |w: [i64; 3]| {
            (ox..ox + SIZE).contains(&w[0])
                && (oy..oy + SIZE).contains(&w[1])
                && (oz..oz + SIZE).contains(&w[2])
        };
        let in_road_band = if oy <= 212 && oy + SIZE >= 16 {
            let (mut lo, mut hi) = (i64::MAX, NAVIGABLE_SOFFIT_Y + 4);
            for dz in [-16i64, 8, 32] {
                for dx in [-16i64, 8, 32] {
                    let h = ctx.height.surface(ctx.seed, ox + dx, oz + dz);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            oy <= hi + 16 && oy + SIZE >= lo - 16
        } else {
            false
        };
        if hits.is_empty() {
            if in_road_band {
                let roads = self.region_roads(ctx, rx, rz);
                apply_empty_chunk(
                    ctx,
                    &self.palette,
                    &self.exclusions,
                    &region.sites,
                    &roads,
                    chunk,
                );
            }
            return;
        }
        // 先绘制区域路网，确保站点主体建筑优先级高于道路。
        if in_road_band {
            let roads = self.region_roads(ctx, rx, rz);
            if !roads.is_empty() {
                apply_roads_in_chunk(ctx.seed, &roads, ctx.height, &self.palette, chunk);
            }
        }
        for site in hits {
            if try_apply_special_site(ctx, site, &self.palette, &self.cache, chunk) {
                continue;
            }
            let [bmin, bmax] = site.bounds;
            let (min_h, _, dh, wp) =
                footprint_relief(ctx.seed, ctx.height, bmin[0], bmin[2], bmax[0], bmax[2]);
            let eff_min_y = min_h.saturating_sub(1).max(1).min(bmin[1]);
            if eff_min_y > oy + SIZE - 1 || bmax[1] < oy {
                continue;
            }
            let compiled = self.cache.compiled(ctx.seed, site.id, || {
                compile_all_pieces(site, &smoke_pieces(site.tier), &self.palette)
            });
            let ops = compiled.bucket(ox, oy, oz);
            let near = |w: [i64; 3], pad: i64| {
                (ox - pad..ox + SIZE + pad).contains(&w[0])
                    && (oy - pad..oy + SIZE + pad).contains(&w[1])
                    && (oz - pad..oz + SIZE + pad).contains(&w[2])
            };
            let weather_src: Vec<_> = compiled
                .buckets
                .values()
                .flatten()
                .copied()
                .filter(|op| near(op.world, 1))
                .collect();
            let protected: BTreeSet<[i64; 3]> = compiled
                .buckets
                .values()
                .flatten()
                .filter(|op| {
                    near(op.world, 2)
                        && (op.pass == Pass::Fixtures || self.palette.env.is_unbreakable(op.block))
                })
                .map(|op| op.world)
                .collect();
            let fire_sources: Vec<[i64; 3]> = compiled
                .buckets
                .values()
                .flatten()
                .filter(|op| {
                    near(op.world, 2)
                        && (op.block == self.palette.campfire
                            || op.block == self.palette.torch
                            || op.block == self.palette.furnace)
                })
                .map(|op| op.world)
                .collect();
            let policy = FoundationPolicy::select(
                dh,
                wp,
                site.metrics.dominant_biome,
                site.tier == Tier::Dungeon,
            );
            let mut extra = build_foundation_ops(
                ctx.seed,
                policy,
                site.metrics.dominant_biome,
                [bmin[0], bmin[2], bmax[0], bmax[2]],
                site.anchor[1],
                ctx.height,
                &self.palette,
                &fire_sources,
            );
            let wctx = WeatherCtx {
                seed: ctx.seed,
                age: AgeProfile::from_site_id(site.id),
                biome: site.metrics.dominant_biome,
                underground: site.tier == Tier::Dungeon,
                protected: &protected,
                fire_sources: &fire_sources,
            };
            extra.extend(weather_ops(&wctx, &weather_src, &self.palette));
            for pass in Pass::ALL {
                for op in ops.iter().chain(extra.iter()) {
                    if op.pass == pass && in_chunk(op.world) {
                        chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                    }
                }
            }
            apply_safety_to_chunk(chunk, &self.palette, site.bounds, false, false);
        }
    }
}
