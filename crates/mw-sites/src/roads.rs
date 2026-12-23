//! 区域结构间路网规划器（受限加布里埃尔图与连接段数据结构）。
//!
//! 仅在存活的 `Tier 1A` 村庄与 `Tier 1B` 高塔（可选纳入 `Tier 0` 奇观入口）之间构建
//! 严格对称、区块顺序无关的稀疏自然连接网。寻路见 [`crate::roads_path`]，栅格化见 [`crate::roads_raster`]。

use crate::plan::Tier;
pub use crate::roads_path::{
    astar_coarse, plan_connector, smooth_chaikin_int, COARSE_STEP, DEEP_OCEAN_Y, MAX_GRID_SIDE,
    WINDOW_PAD,
};
pub use crate::roads_raster::{apply_roads_in_chunk, rasterize_connector_in_chunk};
use crate::sieve::{dist_sq_i128, site_in_cell, PlanCtx, PlannedSite};
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::hash::hash3_versioned;
use mw_worldgen::terrain::HeightSource;
use std::collections::BTreeSet;

/// 加布里埃尔图最大允许直连距离（格）。
pub const MAX_EDGE_LEN: i64 = 640;
/// 最大允许直连距离平方（`i128`）。
pub const MAX_EDGE_LEN_SQ: i128 = (MAX_EDGE_LEN as i128) * (MAX_EDGE_LEN as i128);
const ROAD_SALT: u32 = 0x524F_4144;

/// 规范化的无向边键：恒满足 `self.0 <= self.1`（按字典序 `(x, z)`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EdgeKey(pub [i64; 2], pub [i64; 2]);

impl EdgeKey {
    /// 构造无向边键，`EdgeKey::new(a, b) == EdgeKey::new(b, a)` 恒成立。
    pub fn new(a: [i64; 2], b: [i64; 2]) -> Self {
        if a <= b {
            Self(a, b)
        } else {
            Self(b, a)
        }
    }
}

/// 路网连接段材质与形态分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpanKind {
    /// 乡间土石步道。
    Trail,
    /// 鹅卵石铺面道路。
    CobbleRoad,
    /// 陡坡石阶折返路。
    SteppedSwitchback,
    /// 浅水木质栈桥。
    TimberBridge,
    /// 深谷或高山石砌高架桥。
    StoneViaduct,
}

/// 折线上的连续路段分类区间 `[start_idx..=end_idx]`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadSpan {
    /// 起始路点下标（含）。
    pub start_idx: usize,
    /// 结束路点下标（含）。
    pub end_idx: usize,
    /// 路段形态。
    pub kind: SpanKind,
}

/// 路边叙事锚点类别（每 `48..=80` 格确定性布置）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoadsideKind {
    /// 石堆界碑。
    Cairn,
    /// 路边灯笼柱。
    LanternPost,
}

/// 单个路边锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoadsideAnchor {
    /// 世界地表锚点坐标 `[x, y, z]`。
    pub pos: [i64; 3],
    /// 锚点类别。
    pub kind: RoadsideKind,
}

/// 一条已规划、已平滑且带分段与路边锚点的结构间连接路。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorPlan {
    /// 确定性 64 位连接路编号。
    pub id: u64,
    /// 规范化无向端点键。
    pub edge_key: EdgeKey,
    /// 经过两轮整数 Chaikin 平滑后的有序三维路点。
    pub waypoints: Vec<[i64; 3]>,
    /// 各连续折线段形态分类。
    pub spans: Vec<RoadSpan>,
    /// 沿途每 `48..=80` 格的石堆界碑/灯笼柱锚点。
    pub markers: Vec<RoadsideAnchor>,
}

/// 判断给定站点层级是否参与区域路网连接。
pub const fn is_road_tier(tier: Tier, include_wonders: bool) -> bool {
    match tier {
        Tier::Village | Tier::Tower => true,
        Tier::Wonder => include_wonders,
        Tier::Dungeon | Tier::Outpost => false,
    }
}

/// 计算 `(a, b)` 对称直径圆的 `mid`、`dist_sq` 与安全搜索半径 `r = dist_sq.isqrt() / 2 + 2`。
pub fn gabriel_circle(a: [i64; 2], b: [i64; 2]) -> ([i128; 2], i128, i128) {
    let dx = i128::from(a[0]) - i128::from(b[0]);
    let dz = i128::from(a[1]) - i128::from(b[1]);
    let dist_sq = dx * dx + dz * dz;
    let mid_x = (i128::from(a[0]) + i128::from(b[0])).div_euclid(2);
    let mid_z = (i128::from(a[1]) + i128::from(b[1])).div_euclid(2);
    ([mid_x, mid_z], dist_sq, dist_sq.isqrt() / 2 + 2)
}

/// 纯 `i128` 严格对称的受限加布里埃尔图判据。
pub fn gabriel_edge_kept(a: [i64; 2], b: [i64; 2], candidates: &[[i64; 2]]) -> bool {
    if a == b {
        return false;
    }
    let (mid, dist_sq, r) = gabriel_circle(a, b);
    if dist_sq == 0 || dist_sq > MAX_EDGE_LEN_SQ {
        return false;
    }
    let (min_x, max_x, min_z, max_z) = (mid[0] - r, mid[0] + r, mid[1] - r, mid[1] + r);
    let (ax, az, bx, bz) = (
        i128::from(a[0]),
        i128::from(a[1]),
        i128::from(b[0]),
        i128::from(b[1]),
    );
    for &c in candidates {
        if c == a || c == b {
            continue;
        }
        let (cx, cz) = (i128::from(c[0]), i128::from(c[1]));
        if cx < min_x || cx > max_x || cz < min_z || cz > max_z {
            continue;
        }
        let d2 = (ax - cx) * (ax - cx)
            + (az - cz) * (az - cz)
            + (bx - cx) * (bx - cx)
            + (bz - cz) * (bz - cz);
        if d2 < dist_sq {
            return false;
        }
    }
    true
}

/// 在给定有限存活站点切片上计算严格对称的受限加布里埃尔边集（按 [`EdgeKey`] 升序）。
pub fn gabriel_edges(
    sites: &[PlannedSite],
    include_wonders: bool,
) -> Vec<(EdgeKey, PlannedSite, PlannedSite)> {
    let mut nodes: Vec<PlannedSite> = sites
        .iter()
        .copied()
        .filter(|s| is_road_tier(s.tier, include_wonders))
        .collect();
    nodes.sort_by_key(|s| (s.anchor[0], s.anchor[2], s.id));
    let coords: Vec<[i64; 2]> = nodes.iter().map(|s| [s.anchor[0], s.anchor[2]]).collect();
    let mut out = Vec::new();
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            if gabriel_edge_kept(coords[i], coords[j], &coords) {
                let key = EdgeKey::new(coords[i], coords[j]);
                let pair = if coords[i] <= coords[j] {
                    (nodes[i], nodes[j])
                } else {
                    (nodes[j], nodes[i])
                };
                out.push((key, pair.0, pair.1));
            }
        }
    }
    out.sort_by_key(|(k, _, _)| *k);
    out
}

fn collect_road_nodes(
    ctx: &PlanCtx<'_>,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
    include_wonders: bool,
) -> Vec<PlannedSite> {
    let tiers: &[Tier] = if include_wonders {
        &[Tier::Wonder, Tier::Village, Tier::Tower]
    } else {
        &[Tier::Village, Tier::Tower]
    };
    let mut out = Vec::new();
    for &tier in tiers {
        let cell = tier.spec().cell;
        for cz in min_z.div_euclid(cell)..=max_z.div_euclid(cell) {
            for cx in min_x.div_euclid(cell)..=max_x.div_euclid(cell) {
                if let Some(s) = site_in_cell(ctx, tier, cx, cz) {
                    let [ax, az] = [s.anchor[0], s.anchor[2]];
                    if ax >= min_x && ax <= max_x && az >= min_z && az <= max_z {
                        out.push(s);
                    }
                }
            }
        }
    }
    out.sort_by_key(|s| (s.anchor[0], s.anchor[2], s.id));
    out
}

/// 严格对称地判定世界中两点 `(a, b)` 的受限加布里埃尔边是否保留（跨最多 `±2` 单元）。
pub fn gabriel_edge_in_world(
    ctx: &PlanCtx<'_>,
    a: [i64; 2],
    b: [i64; 2],
    include_wonders: bool,
) -> bool {
    if a == b || dist_sq_i128(a, b) > MAX_EDGE_LEN_SQ {
        return false;
    }
    let (mid, _, r) = gabriel_circle(a, b);
    let clamp = |v: i128| v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    let coords: Vec<[i64; 2]> = collect_road_nodes(
        ctx,
        clamp(mid[0] - r),
        clamp(mid[1] - r),
        clamp(mid[0] + r),
        clamp(mid[1] + r),
        include_wonders,
    )
    .into_iter()
    .map(|s| [s.anchor[0], s.anchor[2]])
    .collect();
    gabriel_edge_kept(a, b, &coords)
}

pub(crate) fn connector_id(seed: i64, key: EdgeKey) -> u64 {
    hash3_versioned(
        1,
        seed,
        ROAD_SALT,
        key.0[0].wrapping_mul(31) ^ key.1[0],
        0,
        key.0[1].wrapping_mul(31) ^ key.1[1],
    )
}

/// 查询包围盒（外扩寻路窗口）与 `[min_x, min_z, max_x, max_z]` 相交的全部连接路规划。
#[allow(clippy::too_many_arguments)]
pub fn plan_roads_in_rect(
    seed: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    ctx: &PlanCtx<'_>,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
    include_wonders: bool,
) -> Vec<ConnectorPlan> {
    let reach = MAX_EDGE_LEN + WINDOW_PAD + 4;
    let nodes = collect_road_nodes(
        ctx,
        min_x.saturating_sub(reach),
        min_z.saturating_sub(reach),
        max_x.saturating_add(reach),
        max_z.saturating_add(reach),
        include_wonders,
    );
    let coords: Vec<[i64; 2]> = nodes.iter().map(|s| [s.anchor[0], s.anchor[2]]).collect();
    let mut seen = BTreeSet::new();
    let mut plans = Vec::new();
    for (i, a) in nodes.iter().enumerate() {
        let axz = coords[i];
        for (j, b) in nodes.iter().enumerate().skip(i + 1) {
            let bxz = coords[j];
            let outside = axz[0].min(bxz[0]).saturating_sub(WINDOW_PAD) > max_x
                || axz[0].max(bxz[0]).saturating_add(WINDOW_PAD) < min_x
                || axz[1].min(bxz[1]).saturating_sub(WINDOW_PAD) > max_z
                || axz[1].max(bxz[1]).saturating_add(WINDOW_PAD) < min_z;
            if outside || dist_sq_i128(axz, bxz) > MAX_EDGE_LEN_SQ {
                continue;
            }
            let key = EdgeKey::new(axz, bxz);
            if !seen.insert(key) || !gabriel_edge_kept(axz, bxz, &coords) {
                continue;
            }
            let (sa, sb) = if axz <= bxz { (*a, *b) } else { (*b, *a) };
            if let Some(plan) = plan_connector(seed, &sa, &sb, height, climate) {
                plans.push(plan);
            }
        }
    }
    plans.sort_by_key(|p| p.edge_key);
    plans
}
