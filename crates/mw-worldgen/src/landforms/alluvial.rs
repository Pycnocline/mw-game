#![forbid(unsafe_code)]
//! 冲积扇、2–3 级平坦阶地、双频辫状河与离轴新月牛轭湖生成模块。
//!
//! 全部新增噪声显式使用 `version = 2` 与纯整数运算，对齐既有 `river` 零线。

use crate::access::{ChunkAccess, SIZE};
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::late_terrain::LateBlocks;
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

/// 山口冲积扇网格单元边长。
pub const CELL_FAN: i64 = 192;
/// 牛轭湖网格单元边长。
pub const CELL_OXBOW: i64 = 128;
/// `AlluvialPlain` 优先级（低于火山、钙华、喀斯特、红崖）。
pub const PRIORITY_ALLUVIAL_PLAIN: u8 = 20;
const RIVER_LAYER: Layer = Layer::new(0x120, 128, 32);
/// `CELL_FAN = 192` 山口冲积扇盐值。
pub const SALT_ALLUVIAL_FAN: u32 = 0xD5A;
/// 辫状河浅槽 A 盐值（间距 20，幅 100）。
pub const SALT_BRAID_A: u32 = 0xD5C;
/// 辫状河浅槽 B 盐值（间距 32，幅 100）。
pub const SALT_BRAID_B: u32 = 0xD5D;
/// `CELL_OXBOW = 128` 牛轭湖站点盐值。
pub const SALT_OXBOW_CELL: u32 = 0xD5E;
/// 牛轭湖形状参数盐值（偏离 `18..=36`、外径 `14..=24`、宽 `5..=8`、缺口 `110°`）。
pub const SALT_OXBOW_SHAPE: u32 = 0xD5F;

/// 单个山口冲积扇几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlluvialFan {
    /// 扇顶世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 半径（`22..=42`）。
    pub radius: i64,
    /// 基准海拔。
    pub base_y: i64,
    /// 抬升高度（`4..=9`）。
    pub height: i64,
}

/// 单个离轴新月牛轭湖几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OxbowLake {
    /// 弧心世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 外径（`14..=24`）。
    pub r_outer: i64,
    /// 槽宽（`5..=8`）。
    pub width: i64,
    /// 朝向主河道、`110°` 缺口 Q8 单位向量。
    pub gap_dir_q8: (i64, i64),
}

impl OxbowLake {
    /// 判断 `(x, z)` 是否落入新月水域（已排除 `110°` 断颈缺口，cos 55° ≈ 587/1024）。
    pub fn contains_water(&self, x: i64, z: i64) -> bool {
        let (dx, dz) = (x - self.center.0, z - self.center.1);
        let (d2, r_in) = (dx * dx + dz * dz, (self.r_outer - self.width).max(5));
        let dot = dx * self.gap_dir_q8.0 + dz * self.gap_dir_q8.1;
        d2 >= r_in * r_in
            && d2 <= self.r_outer.pow(2)
            && !(dot > 0 && dot * 4 > d2.isqrt().max(1) * 587)
    }
    /// 判断 `(x, z)` 是否位于断颈闭合岸堤带内。
    pub fn in_gap_plug(&self, x: i64, z: i64) -> bool {
        let (dx, dz) = (x - self.center.0, z - self.center.1);
        let (d2, r_in) = (dx * dx + dz * dz, (self.r_outer - self.width).max(5));
        let dot = dx * self.gap_dir_q8.0 + dz * self.gap_dir_q8.1;
        d2 >= (r_in - 1).pow(2)
            && d2 <= (self.r_outer + 2).pow(2)
            && dot > 0
            && dot * 4 > d2.isqrt().max(1) * 587
    }
}

/// 构造 `version = 2` 的辫状河浅槽噪声层 A（间距 20，幅 100）。
pub const fn braid_a_layer() -> Layer {
    Layer::new_versioned(2, SALT_BRAID_A, 20, 100)
}
/// 构造 `version = 2` 的辫状河浅槽噪声层 B（间距 32，幅 100）。
pub const fn braid_b_layer() -> Layer {
    Layer::new_versioned(2, SALT_BRAID_B, 32, 100)
}
/// 采样既有 `river` 场值（对齐主河槽零线）。
pub fn river_sample(seed: i64, x: i64, z: i64) -> i64 {
    RIVER_LAYER.sample(seed, x, z)
}
/// 判断地貌省是否允许冲积平原写入。
pub const fn allows_alluvial(p: LandformProvince) -> bool {
    p as u8 == LandformProvince::AlluvialPlain as u8
}
/// 判断宽槽 `|r| < 16` 内 `(x, z)` 是否属于辫状河浅槽。
pub fn is_braid_channel(seed: i64, x: i64, z: i64) -> bool {
    braid_a_layer().sample(seed, x, z).abs() < 18 || braid_b_layer().sample(seed, x, z).abs() < 16
}
/// 计算 `|r| ∈ [12, 60]` 处 2–3 级平坦阶地目标海拔。
pub const fn terrace_height(r_abs: i64) -> Option<i64> {
    match r_abs {
        12..=21 => Some(SEA_LEVEL + 2),
        22 => Some(SEA_LEVEL + 3),
        23..=32 => Some(SEA_LEVEL + 4),
        33 => Some(SEA_LEVEL + 5),
        34..=60 => Some(SEA_LEVEL + 6),
        _ => None,
    }
}
fn d2(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}
fn rnd(h: u64, rot: u32, span: u64, base: i64) -> i64 {
    base + below(h.rotate_left(rot), span) as i64
}
fn bc(ch: &mut dyn ChunkAccess, x: i64, z: i64, r: [i64; 5], b: [BlockId; 4]) {
    let oy = ch.origin().1;
    for y in oy.max(r[0])..=(oy + SIZE - 1).min(r[1]) {
        ch.set(
            x,
            y,
            z,
            b[(y >= r[2]) as usize + (y >= r[3]) as usize + (y >= r[4]) as usize],
        );
    }
}

/// 计算单元 `(fcx, fcz)` 内的山口冲积扇。
pub fn fan_in_cell(ctx: &SurfaceCtx, fcx: i64, fcz: i64) -> Option<AlluvialFan> {
    let s = ctx.gen.seed;
    let h = hash2_versioned(2, s, SALT_ALLUVIAL_FAN, fcx, fcz);
    let (cx, cz) = (
        fcx * CELL_FAN + rnd(h, 0, 96, 48),
        fcz * CELL_FAN + rnd(h, 19, 96, 48),
    );
    let base_y = ctx.gen.height.surface(s, cx, cz);
    if calm_weight(cx, cz) == 0
        || ctx.exclusions.excludes_surface(cx, cz, 42)
        || !allows_alluvial(ctx.provinces.sample(s, cx, cz).province)
        || river_sample(s, cx, cz).abs() < 16
        || !(SEA_LEVEL + 6..=180).contains(&base_y)
    {
        return None;
    }
    let (center, radius, height) = ((cx, cz), rnd(h, 37, 21, 22), rnd(h, 49, 6, 4));
    Some(AlluvialFan {
        center,
        radius,
        base_y,
        height,
    })
}

/// 计算单元 `(ocx, ocz)` 内的离轴新月牛轭湖（两端与主河槽 `|r| < 16` 断开）。
pub fn oxbow_in_cell(ctx: &SurfaceCtx, ocx: i64, ocz: i64) -> Option<OxbowLake> {
    let s = ctx.gen.seed;
    let hc = hash2_versioned(2, s, SALT_OXBOW_CELL, ocx, ocz);
    let hs = hash2_versioned(2, s, SALT_OXBOW_SHAPE, ocx, ocz);
    let (r_outer, width) = (rnd(hs, 16, 11, 14), rnd(hs, 32, 4, 5));
    let (sx, sz) = (
        ocx * CELL_OXBOW + rnd(hc, 0, 80, 24),
        ocz * CELL_OXBOW + rnd(hc, 23, 80, 24),
    );
    for oz in (-32..=32_i64).step_by(8) {
        for ox in (-32..=32_i64).step_by(8) {
            let (cx, cz) = (sx + ox, sz + oz);
            if calm_weight(cx, cz) == 0
                || ctx.exclusions.excludes_surface(cx, cz, r_outer + 2)
                || !allows_alluvial(ctx.provinces.sample(s, cx, cz).province)
                || !(18..=36).contains(&river_sample(s, cx, cz).abs())
            {
                continue;
            }
            let gx = river_sample(s, cx + 4, cz).abs() - river_sample(s, cx - 4, cz).abs();
            let gz = river_sample(s, cx, cz + 4).abs() - river_sample(s, cx, cz - 4).abs();
            let len = (gx * gx + gz * gz).isqrt();
            if len == 0 {
                continue;
            }
            let lk = OxbowLake {
                center: (cx, cz),
                r_outer,
                width,
                gap_dir_q8: (-gx * 256 / len, -gz * 256 / len),
            };
            let sep = |dx, dz| {
                !lk.contains_water(cx + dx, cz + dz)
                    || river_sample(s, cx + dx, cz + dz).abs() >= 18
            };
            if (-r_outer..=r_outer).all(|dz| (-r_outer..=r_outer).all(|dx| sep(dx, dz))) {
                return Some(lk);
            }
        }
    }
    None
}

/// 将冲积扇、平坦阶地、辫状河与牛轭湖写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    apply_with_late(ctx, None, chunk);
}

/// 将冲积平原地貌写入 `chunk`，并可选铺设 `LateBlocks` 中的真实水生植物。
pub fn apply_with_late(ctx: &SurfaceCtx, late: Option<&LateBlocks>, ch: &mut dyn ChunkAccess) {
    let ((ox, _, oz), p, s) = (ch.origin(), ctx.gen.palette, ctx.gen.seed);
    let ps = ctx.portals.portals_in(ctx.gen, ox, oz, ox + 15, oz + 15);
    let ((fx0, fx1), (fz0, fz1)) = (
        chunk_cell_range(ox, CELL_FAN, 48),
        chunk_cell_range(oz, CELL_FAN, 48),
    );
    let ((lx0, lx1), (lz0, lz1)) = (
        chunk_cell_range(ox, CELL_OXBOW, 36),
        chunk_cell_range(oz, CELL_OXBOW, 36),
    );
    let fans: Vec<_> = (fz0..=fz1)
        .flat_map(|z| (fx0..=fx1).filter_map(move |x| fan_in_cell(ctx, x, z)))
        .collect();
    let obs: Vec<_> = (lz0..=lz1)
        .flat_map(|z| (lx0..=lx1).filter_map(move |x| oxbow_in_cell(ctx, x, z)))
        .collect();
    let (cl, si, st, sl) = (p.decor.clay, p.decor.silt, p.stone, SEA_LEVEL);
    let bed = sl - 2;
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let pv = ps
                .iter()
                .any(|q| d2((x, z), (q.anchor.0, q.anchor.2)) <= i64::from(q.radius).pow(2));
            let skip = calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 0) || pv;
            if skip || !allows_alluvial(ctx.provinces.sample(s, x, z).province) {
                continue;
            }
            let (base, r_abs) = (ctx.gen.height.surface(s, x, z), river_sample(s, x, z).abs());
            if let Some(lk) = obs
                .iter()
                .find(|l| l.contains_water(x, z) || l.in_gap_plug(x, z))
            {
                let w = lk.contains_water(x, z);
                let hi = [sl + 2, base.max(sl + 3)][usize::from(w)];
                let r = if w {
                    [bed - 3, hi, bed, bed + 1, sl + 1]
                } else {
                    [bed - 3, hi, sl + 1, sl + 3, sl + 3]
                };
                let b = [[cl, si, si, p.air], [cl, si, p.water, p.air]][usize::from(w)];
                bc(ch, x, z, r, b);
                if let Some(lb) = late {
                    let salt = [SALT_OXBOW_CELL, SALT_OXBOW_SHAPE][usize::from(w)];
                    let v = below(hash2_versioned(2, s, salt, x, z), 100);
                    let f = match (w, v) {
                        (true, 0..=9) => Some((sl + 1, lb.water_lily)),
                        (true, 10..=15) => Some((sl - 1, lb.water_weed)),
                        (true, 16..=21) => Some((sl - 1, lb.kelp)),
                        (false, 0..=13) => Some((sl + 3, lb.cattail)),
                        _ => None,
                    };
                    if let Some((fy, fb)) = f {
                        ch.set(x, fy, z, fb);
                    }
                }
            } else if r_abs < 16 {
                let (br, hi) = (is_braid_channel(s, x, z), base.max(sl + 3));
                let r = if br {
                    [sl - 5, hi, bed - 1, bed + 1, sl + 1]
                } else {
                    [sl - 5, hi, sl, sl + 1, sl + 2]
                };
                let b = [[st, si, p.gravel, p.air], [st, si, p.water, p.air]][usize::from(br)];
                bc(ch, x, z, r, b);
            } else if let Some(ty) = terrace_height(r_abs) {
                let r = [base.min(ty) - 3, base.max(ty) + 1, ty - 1, ty, ty + 1];
                bc(ch, x, z, r, [p.dirt, si, p.grass, p.air]);
            } else if let Some(f) = fans
                .iter()
                .find(|f| d2((x, z), f.center) <= f.radius.pow(2))
            {
                let (d, fr) = (d2((x, z), f.center).isqrt(), f.radius);
                let tp = f.base_y + f.height * (fr - d) / fr.max(1);
                let cp =
                    [p.gravel, si, p.sand][(d * 3 >= fr) as usize + (d * 3 >= fr * 2) as usize];
                let r = [base.min(tp) - 2, tp, tp, tp + 1, tp + 1];
                bc(ch, x, z, r, [si, cp, cp, p.air]);
            }
        }
    }
}
