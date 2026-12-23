//! 喀斯特塔峰（25–65 格高）与水平节理悬挑生成模块。
//!
//! 全部采样显式使用 `version = 2` 与纯整数定点运算，避开原点平缓区与遗迹掩码，
//! 且仅写入实心岩与可选藤蔓装饰，不在悬挑底面挂载重力方块。

use crate::access::{ChunkAccess, SIZE};
use crate::decor::Flora;
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::landforms::chunk_cell_range;
use crate::lattice::Layer;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

const KARST_VERSION: u32 = 2;
/// 峰芯网格单元边长。
pub const CELL_KARST: i64 = 32;
/// 单座喀斯特塔峰最大水平影响半径。
pub const REACH_KARST: i64 = 20;
const POS_MIN: i64 = 4;
const POS_SPAN: u64 = 24;
const TOWER_PERMILLE: u64 = 780;
const MIN_PROV_WEIGHT: i64 = 256;
const MIN_BASE_OFFSET: i64 = 6;
const MAX_TOP_Y: i64 = 240;

/// `CELL_KARST = 32` 格内峰芯偏置盐值。
pub const SALT_KARST_CELL_POS: u32 = 0xD10;
/// 峰高 `H ∈ [25, 65]`、底半径 `R ∈ [8, 16]`、顶半径 `r_top` 参数盐值。
pub const SALT_KARST_TOWER_PARAM: u32 = 0xD11;
/// 水平节理微凹噪声盐值（间距 12，幅 100）。
pub const SALT_KARST_LEDGE: u32 = 0xD12;

/// 单座喀斯特塔峰的确定性几何描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KarstTower {
    /// 所属峰芯格坐标 `(tcx, tcz)`。
    pub cell: (i64, i64),
    /// 峰芯世界 X 坐标。
    pub cx: i64,
    /// 峰芯世界 Z 坐标。
    pub cz: i64,
    /// 峰芯脚部基准地面高度。
    pub base: i64,
    /// 峰高（`25..=65`）。
    pub height: i64,
    /// 底部半径（`8..=16`）。
    pub r_base: i64,
    /// 顶部平顶半径（`>= 2` 且 `< r_base`）。
    pub r_top: i64,
}

impl KarstTower {
    /// 返回塔峰最高点 Y 坐标。
    pub const fn top(&self) -> i64 {
        self.base + self.height
    }
}

/// 纯整数平滑阶跃函数，输入与输出均按 Q10（`0..=1024`）定点化。
pub fn smoothstep_q10(x: i64, e0: i64, e1: i64) -> i64 {
    if e1 <= e0 {
        return if x < e0 { 0 } else { 1024 };
    }
    if x <= e0 {
        return 0;
    }
    if x >= e1 {
        return 1024;
    }
    let t = ((x - e0) * 1024 / (e1 - e0)).clamp(0, 1024);
    t * t * (3072 - 2 * t) / (1024 * 1024)
}

/// 构造 `version = 2` 的水平节理微凹噪声层（间距 12，振幅 100）。
pub const fn ledge_layer() -> Layer {
    Layer::new_versioned(KARST_VERSION, SALT_KARST_LEDGE, 12, 100)
}

/// 计算指定峰芯格 `(tcx, tcz)` 内的喀斯特塔峰；不满足省域/避让条件时返回 `None`。
pub fn tower_in_cell(ctx: &SurfaceCtx, tcx: i64, tcz: i64) -> Option<KarstTower> {
    let seed = ctx.gen.seed;
    let h_pos = hash2_versioned(KARST_VERSION, seed, SALT_KARST_CELL_POS, tcx, tcz);
    if below(h_pos, 1000) >= TOWER_PERMILLE {
        return None;
    }
    let cx = tcx * CELL_KARST + POS_MIN + below(h_pos.rotate_left(17), POS_SPAN) as i64;
    let cz = tcz * CELL_KARST + POS_MIN + below(h_pos.rotate_left(31), POS_SPAN) as i64;
    if calm_weight(cx, cz) == 0 {
        return None;
    }
    let prov = ctx.provinces.sample(seed, cx, cz);
    if prov.province != LandformProvince::KarstTowers || prov.weight_q10 < MIN_PROV_WEIGHT {
        return None;
    }
    let h_par = hash2_versioned(KARST_VERSION, seed, SALT_KARST_TOWER_PARAM, tcx, tcz);
    let height = 25 + below(h_par, 41) as i64;
    let r_base = 8 + below(h_par.rotate_left(16), 9) as i64;
    if ctx.exclusions.excludes_surface(cx, cz, r_base) {
        return None;
    }
    let base = ctx.gen.height.surface(seed, cx, cz);
    if base < SEA_LEVEL - MIN_BASE_OFFSET || base + height > MAX_TOP_Y {
        return None;
    }
    let top_span = ((r_base / 2).max(2) - 1) as u64;
    let r_top = (2 + below(h_par.rotate_left(32), top_span) as i64).min(r_base - 2);
    Some(KarstTower {
        cell: (tcx, tcz),
        cx,
        cz,
        base,
        height,
        r_base,
        r_top,
    })
}

/// 返回在 `(x, z)` 周围 `REACH_KARST` 范围内可能覆盖该列的全部塔峰。
pub fn towers_near(ctx: &SurfaceCtx, x: i64, z: i64) -> Vec<KarstTower> {
    let mut out = Vec::new();
    let (cx0, cx1) = (
        (x - REACH_KARST).div_euclid(CELL_KARST),
        (x + REACH_KARST).div_euclid(CELL_KARST),
    );
    let (cz0, cz1) = (
        (z - REACH_KARST).div_euclid(CELL_KARST),
        (z + REACH_KARST).div_euclid(CELL_KARST),
    );
    for tcz in cz0..=cz1 {
        for tcx in cx0..=cx1 {
            if let Some(t) = tower_in_cell(ctx, tcx, tcz) {
                let (dx, dz) = (x - t.cx, z - t.cz);
                if dx * dx + dz * dz <= t.r_base * t.r_base {
                    out.push(t);
                }
            }
        }
    }
    out
}

/// 按规范公式计算塔峰在 `(x, z)` 处的无节理理论抬升高度 `dh`。
pub fn tower_height_at(tower: &KarstTower, x: i64, z: i64) -> i64 {
    let (dx, dz) = (x - tower.cx, z - tower.cz);
    let d = (dx * dx + dz * dz).isqrt();
    if d > tower.r_base {
        return 0;
    }
    let u = (d * 1024 / tower.r_base).clamp(0, 1024);
    let r_top_q10 = tower.r_top * 1024 / tower.r_base;
    tower.height * (1024 - smoothstep_q10(u, r_top_q10, 1024)) / 1024
}

/// 判断体素 `(x, y, z)` 是否位于塔峰实体内部（含水平节理悬挑收缩）。
pub fn tower_solid_at(tower: &KarstTower, x: i64, y: i64, z: i64, ledge_noise: i64) -> bool {
    let top = tower.top();
    if y > top || y < tower.base - 2 {
        return false;
    }
    let (dx, dz) = (x - tower.cx, z - tower.cz);
    let d = (dx * dx + dz * dz).isqrt();
    let in_band = y >= tower.base + 4 && y <= top - 3;
    let d_eff = if in_band && (y + ledge_noise / 25).rem_euclid(7) == 0 {
        d + 1
    } else {
        d
    };
    if d_eff > tower.r_base {
        return false;
    }
    let u = (d_eff * 1024 / tower.r_base).clamp(0, 1024);
    let r_top_q10 = tower.r_top * 1024 / tower.r_base;
    let dh = tower.height * (1024 - smoothstep_q10(u, r_top_q10, 1024)) / 1024;
    dh > 0 && y <= tower.base + dh
}

/// 计算 `(x, z)` 处基础地形与全部邻近塔峰叠加后的最高实心高度。
pub fn surface_with_karst(ctx: &SurfaceCtx, x: i64, z: i64) -> i64 {
    let mut top = ctx.gen.height.surface(ctx.gen.seed, x, z);
    for t in towers_near(ctx, x, z) {
        let dh = tower_height_at(&t, x, z);
        if dh > 0 {
            top = top.max(t.base + dh);
        }
    }
    top
}

/// 将覆盖当前区块的全部喀斯特塔峰写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (p, seed, ledges) = (ctx.gen.palette, ctx.gen.seed, ledge_layer());
    let (cx0, cx1) = chunk_cell_range(ox, CELL_KARST, REACH_KARST);
    let (cz0, cz1) = chunk_cell_range(oz, CELL_KARST, REACH_KARST);
    for tcz in cz0..=cz1 {
        for tcx in cx0..=cx1 {
            let Some(t) = tower_in_cell(ctx, tcx, tcz) else {
                continue;
            };
            if oy > t.top() + 1 || oy + SIZE <= t.base - 2 {
                continue;
            }
            for z in oz.max(t.cz - t.r_base)..=(oz + SIZE - 1).min(t.cz + t.r_base) {
                for x in ox.max(t.cx - t.r_base)..=(ox + SIZE - 1).min(t.cx + t.r_base) {
                    let dh = tower_height_at(&t, x, z);
                    if dh <= 0 {
                        continue;
                    }
                    let local_h = ctx.gen.height.surface(seed, x, z);
                    let ln = ledges.sample(seed, x, z);
                    for y in oy.max(local_h.min(t.base))..=(oy + SIZE - 1).min(t.base + dh) {
                        if tower_solid_at(&t, x, y, z, ln) {
                            let top = !tower_solid_at(&t, x, y + 1, z, ln);
                            chunk.set(
                                x,
                                y,
                                z,
                                if top {
                                    p.decor.moss_stone
                                } else {
                                    p.decor.limestone
                                },
                            );
                        } else if tower_solid_at(&t, x, y + 1, z, ln)
                            && chunk.get(x, y, z) == Some(p.air)
                            && below(
                                hash3_versioned(KARST_VERSION, seed, SALT_KARST_LEDGE, x, y, z),
                                100,
                            ) < 28
                        {
                            chunk.set(x, y, z, p.decor.flora(Flora::Vine));
                        }
                    }
                }
            }
        }
    }
}
