//! `SiteStage`：实现 `mw_worldgen::Stage` 的区块顺序无关微观栅格化阶段。
//!
//! 在 `"frontier"` 预设中插入 `specialty` 之后、`support` 之前：
//! `trees → fluid-markers → decor → cave-flora → specialty → sites → support`。

use crate::cache::{RegionPlan, SiteCache, REGION_SIZE};
use crate::ir::{compile_site_pieces, smoke_pieces, Pass};
use crate::palette::BlockPalette;
use crate::plan::ExclusionSet;
use crate::sieve::{sites_in_padded_rect, PlanCtx};
use mw_worldgen::access::SIZE;
use mw_worldgen::{ChunkAccess, GenCtx, Stage};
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
            if site.overlaps_chunk_xz(ox, oz) && site.overlaps_chunk_y(oy) {
                hits.push(site);
            }
        }
        if hits.is_empty() {
            return;
        }
        // `region.sites` 已按 `rank` 升序排列；按站点 `rank` 升序、再按 6 遍顺序写入。
        for site in hits {
            let compiled = self.cache.compiled(ctx.seed, site.id, || {
                compile_site_pieces(site, &smoke_pieces(site.tier), &self.palette)
            });
            let ops = compiled.bucket(ox, oy, oz);
            if ops.is_empty() {
                continue;
            }
            for pass in Pass::ALL {
                for op in ops {
                    if op.pass != pass {
                        continue;
                    }
                    let [wx, wy, wz] = op.world;
                    if (ox..ox + SIZE).contains(&wx)
                        && (oy..oy + SIZE).contains(&wy)
                        && (oz..oz + SIZE).contains(&wz)
                    {
                        chunk.set(wx, wy, wz, op.block);
                    }
                }
            }
        }
    }
}
