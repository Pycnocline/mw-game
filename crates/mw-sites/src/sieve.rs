//! 无环两轮优先级筛除（Two-Round Acyclic Priority Sieve）。
//!
//! 全序键为 `(tier_asc, priority_hash_desc, cell_z, cell_x)`，层级顺序严格无环，
//! 任意区块与区域均可在 `O(1)` 有界邻域内得出一致裁决，绝不依赖加载顺序。

use crate::huts::{select_hut_archetype, HutArchetype};
use crate::plan::{
    candidate_in_cell, sample_metrics, ExclusionSet, SiteCandidate, SiteMetrics, Tier,
    TOWER_VILLAGE_MIN_DIST,
};
use crate::towers::{select_tower_archetype, tower_bounds, TowerArchetype};
use crate::villages::{select_village_archetype, village_bounds, VillageArchetype};
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::cmp::Reverse;

/// 站点不可变全序优先级键。数值越小优先级越高。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rank(pub u8, pub Reverse<u64>, pub i64, pub i64);

impl Rank {
    /// 从候选构造全序优先级键。
    pub const fn of(c: &SiteCandidate) -> Self {
        Self(c.tier as u8, Reverse(c.priority_hash), c.cell[1], c.cell[0])
    }
}

/// 通过两轮筛除后的最终存活站点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedSite {
    /// 稳定 64 位站点标识。
    pub id: u64,
    /// 所属层级。
    pub tier: Tier,
    /// 所在单元 `(cx, cz)`。
    pub cell: [i64; 2],
    /// 原型编号。
    pub archetype: u16,
    /// 不可变全序键。
    pub rank: Rank,
    /// 锚点世界坐标 `[x, y, z]`。
    pub anchor: [i64; 3],
    /// 实际结构三维包围盒 `[min, max]`（含边界）。
    pub bounds: [[i64; 3]; 2],
    /// 带安全边距的预留水平包围盒 `[min_x, min_z, max_x, max_z]`（含边界）。
    pub padded_xz: [i64; 4],
    /// 选址适建性指标。
    pub metrics: SiteMetrics,
}

impl PlannedSite {
    /// 判定该站点的实际包围盒是否与水平区块 `[ox..ox+16, oz..oz+16]` 相交。
    pub fn overlaps_chunk_xz(&self, ox: i64, oz: i64) -> bool {
        let [min, max] = self.bounds;
        min[0] <= ox + 15 && max[0] >= ox && min[2] <= oz + 15 && max[2] >= oz
    }

    /// 判定该站点的实际包围盒是否与竖直区块 `[oy..oy+16]` 相交。
    pub fn overlaps_chunk_y(&self, oy: i64) -> bool {
        let [min, max] = self.bounds;
        min[1] <= oy + 15 && max[1] >= oy
    }

    /// 判定该站点的实际包围盒是否与水平矩形 `[min_x, min_z, max_x, max_z]` 相交。
    pub fn overlaps_rect_xz(&self, min_x: i64, min_z: i64, max_x: i64, max_z: i64) -> bool {
        let [min, max] = self.bounds;
        min[0] <= max_x && max[0] >= min_x && min[2] <= max_z && max[2] >= min_z
    }
}

/// 区域规划查询环境。
pub struct PlanCtx<'a> {
    /// 世界种子。
    pub seed: i64,
    /// 高度来源（纯函数）。
    pub height: &'a dyn HeightSource,
    /// 气候来源（纯函数）。
    pub climate: &'a dyn ClimateSource,
    /// 只读排除区集合。
    pub exclusions: &'a ExclusionSet,
}

/// 按层级判定地形适建性是否达标。
fn is_suitable(tier: Tier, m: &SiteMetrics) -> bool {
    match tier {
        Tier::Wonder => m.water_permille <= 500 && m.relief <= 48 && m.min_h >= 40,
        Tier::Village => {
            m.water_permille <= 350 && m.relief <= 26 && m.max_step <= 16 && m.mean_h >= SEA_LEVEL
        }
        Tier::Tower => m.water_permille <= 400 && m.relief <= 28 && m.mean_h >= SEA_LEVEL - 2,
        Tier::Dungeon => m.water_permille <= 600 && m.relief <= 32 && m.mean_h >= SEA_LEVEL - 10,
        Tier::Outpost => m.water_permille <= 780 && m.relief <= 16 && m.mean_h >= SEA_LEVEL - 1,
    }
}

/// 两个水平包围盒 `[min_x, min_z, max_x, max_z]` 是否相交（含边界）。
fn aabb_overlaps(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

/// 两点水平距离平方（`i128`，避免溢出）。
pub fn dist_sq_i128(a: [i64; 2], b: [i64; 2]) -> i128 {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dz = i128::from(a[1]) - i128::from(b[1]);
    dx * dx + dz * dz
}

/// 各层级的紧凑原型三维半宽/上下高度（实际几何始终落在 `bounds` 内且不超过 `R_max`）。
fn proto_bounds(site_id: u64, tier: Tier, archetype: u16, anchor: [i64; 3]) -> [[i64; 3]; 2] {
    if tier == Tier::Outpost {
        if let Some(arch) = HutArchetype::from_u16(archetype) {
            let (hx, hz, below_y, above_y) = arch.extents();
            return [
                [anchor[0] - hx, (anchor[1] - below_y).max(2), anchor[2] - hz],
                [
                    anchor[0] + hx,
                    (anchor[1] + above_y).min(248),
                    anchor[2] + hz,
                ],
            ];
        }
    }
    if tier == Tier::Tower {
        if let Some(arch) = TowerArchetype::from_u16(archetype) {
            return tower_bounds(site_id, arch, anchor);
        }
    }
    if tier == Tier::Village {
        if let Some(arch) = VillageArchetype::from_u16(archetype) {
            return village_bounds(arch, anchor);
        }
    }
    let (hw, below_y, above_y) = match tier {
        Tier::Wonder => (10, 4, 18),
        Tier::Village => (32, 6, 14),
        Tier::Tower => (5, 3, 18),
        Tier::Dungeon => (7, 12, 6),
        Tier::Outpost => (6, 9, 16),
    };
    [
        [anchor[0] - hw, (anchor[1] - below_y).max(2), anchor[2] - hw],
        [
            anchor[0] + hw,
            (anchor[1] + above_y).min(248),
            anchor[2] + hw,
        ],
    ]
}

/// 第 1 轮（独立准入）：适建性、全局排除区、以及与严格更高层级存活站点 `AABB_pad` 无重叠。
fn round1_admit(ctx: &PlanCtx<'_>, c: &SiteCandidate) -> Option<(SiteMetrics, u16)> {
    let padded = c.padded_xz();
    if ctx
        .exclusions
        .intersects_aabb(padded[0], padded[1], padded[2], padded[3])
    {
        return None;
    }
    // 严格更高层级检查（因 Tier::ALL 严格无环，无递归）。
    for higher in Tier::ALL {
        if (higher as u8) >= (c.tier as u8) {
            break;
        }
        let hs = higher.spec();
        let extra = if c.tier == Tier::Tower && higher == Tier::Village {
            TOWER_VILLAGE_MIN_DIST
        } else {
            0
        };
        let reach = hs.max_radius + hs.pad + extra;
        let x0 = padded[0].saturating_sub(reach).div_euclid(hs.cell);
        let x1 = padded[2].saturating_add(reach).div_euclid(hs.cell);
        let z0 = padded[1].saturating_sub(reach).div_euclid(hs.cell);
        let z1 = padded[3].saturating_add(reach).div_euclid(hs.cell);
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                let Some(hc) = candidate_in_cell(ctx.seed, higher, cx, cz) else {
                    continue;
                };
                let min_d = i128::from(extra);
                let too_close = extra > 0 && dist_sq_i128(c.center, hc.center) < min_d * min_d;
                if !aabb_overlaps(padded, hc.padded_xz()) && !too_close {
                    continue;
                }
                if site_in_cell(ctx, higher, cx, cz).is_some() {
                    return None;
                }
            }
        }
    }
    let metrics = sample_metrics(
        ctx.seed,
        ctx.height,
        ctx.climate,
        c.center[0],
        c.center[1],
        c.radius.min(16),
    );
    if !is_suitable(c.tier, &metrics) {
        return None;
    }
    let arch = if c.tier == Tier::Outpost {
        select_hut_archetype(ctx.seed, c.id, &metrics)? as u16
    } else if c.tier == Tier::Tower {
        select_tower_archetype(ctx.seed, c.id, c.center, &metrics)? as u16
    } else if c.tier == Tier::Village {
        select_village_archetype(ctx.seed, c.id, &metrics)? as u16
    } else {
        c.archetype
    };
    Some((metrics, arch))
}

/// 检查给定单元在指定层级的候选是否通过第 1 轮独立准入。
fn round1_survives(
    ctx: &PlanCtx<'_>,
    tier: Tier,
    cx: i64,
    cz: i64,
) -> Option<(SiteCandidate, SiteMetrics, u16)> {
    let cand = candidate_in_cell(ctx.seed, tier, cx, cz)?;
    let (metrics, arch) = round1_admit(ctx, &cand)?;
    Some((cand, metrics, arch))
}

/// 计算指定层级单元格 `(cx, cz)` 的最终存活站点（严格两轮无环裁决）。
pub fn site_in_cell(ctx: &PlanCtx<'_>, tier: Tier, cx: i64, cz: i64) -> Option<PlannedSite> {
    let (cand, metrics, archetype) = round1_survives(ctx, tier, cx, cz)?;
    let spec = tier.spec();
    let my_rank = Rank::of(&cand);
    let my_pad = cand.padded_xz();
    let min_dist_sq = i128::from(spec.min_dist) * i128::from(spec.min_dist);

    // 第 2 轮（同级单跳 3×3 保守消重）：仅让位于优先级严格更高且通过第 1 轮的邻近候选。
    for dz in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dz == 0 {
                continue;
            }
            let (nx, nz) = (cx + dx, cz + dz);
            let Some((other, _, _)) = round1_survives(ctx, tier, nx, nz) else {
                continue;
            };
            if Rank::of(&other) < my_rank
                && (dist_sq_i128(cand.center, other.center) < min_dist_sq
                    || aabb_overlaps(my_pad, other.padded_xz()))
            {
                return None;
            }
        }
    }

    let ay = metrics.mean_h.clamp(16, 210);
    let anchor = [cand.center[0], ay, cand.center[1]];
    let bounds = proto_bounds(cand.id, tier, archetype, anchor);
    Some(PlannedSite {
        id: cand.id,
        tier,
        cell: cand.cell,
        archetype,
        rank: my_rank,
        anchor,
        bounds,
        padded_xz: my_pad,
        metrics,
    })
}

/// 查询预留包围盒与水平矩形 `[min_x, min_z, max_x, max_z]`（含边界）相交的全部存活站点，
/// 结果严格按 [`Rank`] 升序排列。
pub fn sites_in_padded_rect(
    ctx: &PlanCtx<'_>,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
) -> Vec<PlannedSite> {
    let mut out = Vec::new();
    for tier in Tier::ALL {
        let spec = tier.spec();
        let reach = spec.max_radius + spec.pad;
        let x0 = min_x.saturating_sub(reach).div_euclid(spec.cell);
        let x1 = max_x.saturating_add(reach).div_euclid(spec.cell);
        let z0 = min_z.saturating_sub(reach).div_euclid(spec.cell);
        let z1 = max_z.saturating_add(reach).div_euclid(spec.cell);
        for cz in z0..=z1 {
            for cx in x0..=x1 {
                if let Some(site) = site_in_cell(ctx, tier, cx, cz) {
                    if aabb_overlaps(site.padded_xz, [min_x, min_z, max_x, max_z]) {
                        out.push(site);
                    }
                }
            }
        }
    }
    out.sort_by_key(|s| s.rank);
    out
}
