//! `SiteStage`：实现 `mw_worldgen::Stage` 的区块顺序无关微观栅格化阶段。
//!
//! 在 `"frontier"` 预设中插入 `specialty` 之后、`support` 之前：
//! `trees → fluid-markers → decor → cave-flora → specialty → sites → support`。

use crate::cache::{RegionPlan, SiteCache, REGION_SIZE};
use crate::foundation::{build_foundation_ops, footprint_relief, FoundationPolicy};
use crate::grammar::compile_all_pieces;
use crate::huts::waymarker::{build_waymarker_ops, waymarker_in_cell, WAYMARKER_CELL};
use crate::huts::{build_hut_ops, hut_age_profile, HutArchetype};
use crate::ir::{smoke_pieces, Pass};
use crate::palette::BlockPalette;
use crate::plan::{ExclusionSet, Tier};
use crate::sieve::{sites_in_padded_rect, PlanCtx};
use crate::towers::{build_tower_ops, tower_age_profile, TowerArchetype};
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
            let min_x = rx * REGION_SIZE;
            let min_z = rz * REGION_SIZE;
            let max_x = min_x + REGION_SIZE - 1;
            let max_z = min_z + REGION_SIZE - 1;
            let pctx = PlanCtx {
                seed: ctx.seed,
                height: ctx.height,
                climate: ctx.climate,
                exclusions: &self.exclusions,
            };
            let sites = sites_in_padded_rect(&pctx, min_x, min_z, max_x, max_z)
                .into_iter()
                .filter(|s| s.overlaps_rect_xz(min_x, min_z, max_x, max_z))
                .collect();
            RegionPlan { sites }
        })
    }
}

impl Stage for SiteStage {
    fn name(&self) -> &'static str {
        "sites"
    }

    fn apply(&self, ctx: &GenCtx<'_>, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        // 空区块极速早退：查询 16×16 区块所属宏观区域缓存，通常 0–2 个站点。
        let rx = ox.div_euclid(REGION_SIZE);
        let rz = oz.div_euclid(REGION_SIZE);
        let region = self.region_plan(ctx, rx, rz);
        let mut hits = Vec::new();
        for site in &region.sites {
            if site.overlaps_chunk_xz(ox, oz) {
                hits.push(site);
            }
        }
        let in_chunk = |w: [i64; 3]| {
            (ox..ox + SIZE).contains(&w[0])
                && (oy..oy + SIZE).contains(&w[1])
                && (oz..oz + SIZE).contains(&w[2])
        };
        if hits.is_empty() {
            // 微型道路叙事点：仅在可能相交且非高空早退区块查询。
            if oy <= 232 && oy + SIZE >= 16 {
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
                            &self.exclusions,
                            &region.sites,
                        ) {
                            if m.anchor[1] + 3 >= oy && m.anchor[1] < oy + SIZE {
                                for op in build_waymarker_ops(m, &self.palette) {
                                    if in_chunk(op.world) {
                                        chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return;
        }
        // `region.sites` 已按 `rank` 升序排列；按站点 `rank` 升序、再按 6 遍顺序写入。
        for site in hits {
            let [bmin, bmax] = site.bounds;
            if site.tier == Tier::Outpost {
                if let Some(arch) = HutArchetype::from_u16(site.archetype) {
                    if bmin[1] > oy + SIZE - 1 || bmax[1] < oy {
                        continue;
                    }
                    let hut = build_hut_ops(ctx.seed, site, arch, ctx.height, &self.palette);
                    let wctx = WeatherCtx {
                        seed: ctx.seed,
                        age: hut_age_profile(site.id),
                        biome: site.metrics.dominant_biome,
                        underground: false,
                        protected: &hut.protected,
                        fire_sources: &hut.fires,
                    };
                    let mut wops = weather_ops(&wctx, &hut.ops, &self.palette);
                    wops.retain(|op| !hut.protected.contains(&op.world) && in_chunk(op.world));
                    for pass in Pass::ALL {
                        for op in hut.ops.iter().chain(wops.iter()) {
                            if op.pass == pass && in_chunk(op.world) {
                                chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                            }
                        }
                    }
                    apply_safety_to_chunk(
                        chunk,
                        &self.palette,
                        site.bounds,
                        false,
                        arch.allows_water(),
                    );
                    continue;
                }
            }
            if site.tier == Tier::Tower {
                if let Some(arch) = TowerArchetype::from_u16(site.archetype) {
                    let (min_h, _, _, _) =
                        footprint_relief(ctx.seed, ctx.height, bmin[0], bmin[2], bmax[0], bmax[2]);
                    let eff_min_y = min_h.saturating_sub(2).max(1).min(bmin[1]);
                    if eff_min_y > oy + SIZE - 1 || bmax[1] < oy {
                        continue;
                    }
                    let tw = build_tower_ops(ctx.seed, site, arch, ctx.height, &self.palette);
                    let wctx = WeatherCtx {
                        seed: ctx.seed,
                        age: tower_age_profile(site.id),
                        biome: site.metrics.dominant_biome,
                        underground: false,
                        protected: &tw.protected,
                        fire_sources: &tw.fires,
                    };
                    let mut wops = weather_ops(&wctx, &tw.ops, &self.palette);
                    wops.retain(|op| !tw.protected.contains(&op.world) && in_chunk(op.world));
                    for pass in Pass::ALL {
                        for op in tw.ops.iter().chain(wops.iter()) {
                            if op.pass == pass && in_chunk(op.world) {
                                chunk.set(op.world[0], op.world[1], op.world[2], op.block);
                            }
                        }
                    }
                    apply_safety_to_chunk(
                        chunk,
                        &self.palette,
                        site.bounds,
                        false,
                        arch.allows_water(),
                    );
                    continue;
                }
            }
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
