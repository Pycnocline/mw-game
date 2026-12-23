#![forbid(unsafe_code)]
//! 火山口湖、交错六棱玄武岩海崖与底切悬挑海蚀柱（显式 `version = 2`、纯整数）。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::ColumnEnvelope;
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

/// 火山锥网格单元边长。
pub const CELL_VOLCANO: i64 = 384;
/// 海蚀柱网格单元边长。
pub const CELL_STACK: i64 = 96;
/// 火山锥顶最大海拔钳制（避撞地形 `230` 顶）。
pub const MAX_VOLCANO_PEAK: i64 = 228;
/// `VolcanicCoast` 奇观重叠优先级（低于 `ExclusionMask` 与 `PortalCarve`）。
pub const PRIORITY_VOLCANIC_COAST: u8 = 100;
/// `CELL_VOLCANO = 384` 火山站点盐值。
pub const SALT_VOLCANO_SITE: u32 = 0xD50;
/// 火山半径、锥高、骤降与熔岩池（15%）盐值。
pub const SALT_VOLCANO_PARAM: u32 = 0xD51;
/// 外坡辐射沟谷噪声盐值（间距 32，幅 100）。
pub const SALT_VOLCANO_GULLY: u32 = 0xD52;
/// 海崖六棱柱顶高差（`1..=4`）盐值。
pub const SALT_BASALT_HEX: u32 = 0xD54;
/// `CELL_STACK = 96` 海蚀柱门控盐值。
pub const SALT_SEASTACK_CELL: u32 = 0xD56;
/// 海蚀柱高 `16..=38`、距岸 `8..=28`、底切 `1..=2` 参数盐值。
pub const SALT_SEASTACK_PARAM: u32 = 0xD57;

/// 单座破火山口火山锥几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volcano {
    /// 中心世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 外坡半径（`72..=116`）。
    pub r_out: i64,
    /// 火口缘半径（`18..=34`）。
    pub r_cr: i64,
    /// 火口缘海拔（`<= 228`）。
    pub rim_y: i64,
    /// 盆底海拔。
    pub floor_y: i64,
    /// 湖面或熔岩池液面海拔。
    pub fluid_y: i64,
    /// 是否为熔岩池（15%）。
    pub is_lava_pool: bool,
}

/// 单座底切悬挑海蚀柱几何。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeaStack {
    /// 中心世界 `(cx, cz)`。
    pub center: (i64, i64),
    /// 高出 `SEA_LEVEL` 的高度（`16..=38`）。
    pub height: i64,
    /// 底部内收格数（`1..=2`）。
    pub undercut: i64,
    /// 上部半径（`4..=6`）。
    pub r_top: i64,
    /// 凹槽半径（`r_top - undercut`）。
    pub r_base: i64,
    /// 海底海拔（`< SEA_LEVEL`）。
    pub bed_y: i64,
}

/// 构造 `version = 2` 的外坡辐射沟谷噪声层（间距 32，幅 100）。
pub const fn gully_layer() -> Layer {
    Layer::new_versioned(2, SALT_VOLCANO_GULLY, 32, 100)
}
/// 计算 `(x, z)` 处交错六棱柱顶高差（`1..=4`，`col_w = 4, col_h = 3`）。
pub fn hex_column_step(seed: i64, x: i64, z: i64) -> i64 {
    let row = z.div_euclid(3);
    let col = (x + row.rem_euclid(2) * 2).div_euclid(4);
    1 + below(hash2_versioned(2, seed, SALT_BASALT_HEX, col, row), 4) as i64
}
fn is_volc(ctx: &SurfaceCtx, x: i64, z: i64) -> bool {
    let p = ctx.provinces.sample(ctx.gen.seed, x, z);
    p.province == LandformProvince::VolcanicCoast && p.weight_q10 >= 128
}
fn d2(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}
fn rnd(h: u64, rot: u32, span: u64, base: i64) -> i64 {
    base + below(h.rotate_left(rot), span) as i64
}
fn near_vols(ctx: &SurfaceCtx, ox: i64, oz: i64, sp: i64) -> Vec<Volcano> {
    let (x0, x1) = chunk_cell_range(ox, CELL_VOLCANO, 128 + sp);
    let (z0, z1) = chunk_cell_range(oz, CELL_VOLCANO, 128 + sp);
    let mut out = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            out.extend(volcano_in_cell(ctx, x, z));
        }
    }
    out
}

/// 计算单元 `(vcx, vcz)` 内的破火山口火山锥。
pub fn volcano_in_cell(ctx: &SurfaceCtx, vcx: i64, vcz: i64) -> Option<Volcano> {
    let s = ctx.gen.seed;
    let hs = hash2_versioned(2, s, SALT_VOLCANO_SITE, vcx, vcz);
    let (cx, cz) = (
        vcx * CELL_VOLCANO + rnd(hs, 0, 144, 120),
        vcz * CELL_VOLCANO + rnd(hs, 17, 144, 120),
    );
    let hp = hash2_versioned(2, s, SALT_VOLCANO_PARAM, vcx, vcz);
    let (r_out, r_cr) = (rnd(hp, 0, 45, 72), rnd(hp, 16, 17, 18));
    let (h_cone, drop) = (rnd(hp, 32, 41, 55), rnd(hp, 48, 21, 22));
    let base = ctx.gen.height.surface(s, cx, cz);
    let rim_y = (base + h_cone).min(MAX_VOLCANO_PEAK);
    if calm_weight(cx, cz) == 0
        || !is_volc(ctx, cx, cz)
        || ctx.exclusions.excludes_surface(cx, cz, r_out)
        || rim_y < drop + 16
        || rim_y - base < 24
    {
        return None;
    }
    let floor_y = (rim_y - drop).max(16);
    Some(Volcano {
        center: (cx, cz),
        r_out,
        r_cr,
        rim_y,
        floor_y,
        fluid_y: floor_y + (drop / 2).clamp(6, 16),
        is_lava_pool: below(hp.rotate_left(56), 100) < 15,
    })
}

/// 采样列 `(x, z)` 在指定火山锥下的 `(高度, 是否在火口内)`。
pub fn volcano_column(v: &Volcano, s: i64, x: i64, z: i64, base: i64) -> Option<(i64, bool)> {
    let (dx, dz) = (x - v.center.0, z - v.center.1);
    let r = (dx * dx + dz * dz).isqrt();
    if r > v.r_out {
        return None;
    }
    if r <= v.r_cr {
        let u = (r * 1024 / v.r_cr.max(1)).clamp(0, 1024);
        let y = v.floor_y + (v.rim_y - v.floor_y) * (u * u / 1024 * u / 1024) / 1024;
        return Some((y.min(MAX_VOLCANO_PEAK), true));
    }
    let t = ((v.r_out - r) * 1024 / (v.r_out - v.r_cr).max(1)).clamp(0, 1024);
    let g = gully_layer().sample(s, v.center.0 + dx * 64 / r, v.center.1 + dz * 64 / r);
    let gd = (if g < 0 { g * 8 } else { g * 3 }) / 100 * (t * (1024 - t) / 256) / 1024;
    let h = base + (v.rim_y - base) * (t * t / 1024) / 1024 + gd;
    Some((h.clamp(base.min(4), MAX_VOLCANO_PEAK), false))
}

/// 将破火山口盆底高度写入 [`ColumnEnvelope::carve_hint`]。
pub fn apply_volcano_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 0) {
        return;
    }
    let base = ctx.gen.height.surface(ctx.gen.seed, x, z);
    for v in near_vols(ctx, x, z, 0) {
        if let Some((y, true)) = volcano_column(&v, ctx.gen.seed, x, z, base) {
            env.carve_hint = Some(env.carve_hint.map_or(y, |c| c.min(y)));
        }
    }
}

/// 计算单元 `(scx, scz)` 内的底切悬挑海蚀柱。
pub fn seastack_in_cell(ctx: &SurfaceCtx, scx: i64, scz: i64) -> Option<SeaStack> {
    let s = ctx.gen.seed;
    let hc = hash2_versioned(2, s, SALT_SEASTACK_CELL, scx, scz);
    let hp = hash2_versioned(2, s, SALT_SEASTACK_PARAM, scx, scz);
    let (height, sd) = (rnd(hp, 0, 23, 16), rnd(hp, 16, 21, 8));
    let (undercut, r_top) = (rnd(hp, 32, 2, 1), rnd(hp, 48, 3, 4));
    let sx = scx * CELL_STACK + rnd(hc, 0, 72, 12);
    let sz = scz * CELL_STACK + rnd(hc, 21, 72, 12);
    let rg = r_top + 2;
    let surf = |px, pz| ctx.gen.height.surface(s, px, pz);
    for oz in (-24..=24_i64).step_by(8) {
        for ox in (-24..=24_i64).step_by(8) {
            let (x, z) = (sx + ox, sz + oz);
            let bed_y = surf(x, z);
            if calm_weight(x, z) == 0
                || ctx.exclusions.excludes_surface(x, z, rg + 1)
                || !is_volc(ctx, x, z)
                || bed_y >= SEA_LEVEL - 1
                || bed_y + height > 228
            {
                continue;
            }
            let water = (-1..=1).all(|a| {
                (-1..=1).all(|b| (a == 0 && b == 0) || surf(x + a * rg, z + b * rg) < SEA_LEVEL)
            });
            let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let land = (8..=sd.max(20)).step_by(4).any(|d| {
                dirs.iter()
                    .any(|&(a, b)| surf(x + a * d, z + b * d) >= SEA_LEVEL)
            });
            let far = near_vols(ctx, x, z, 0)
                .iter()
                .all(|v| d2((x, z), v.center) > (v.r_out + 4).pow(2));
            if water && land && far {
                let (center, r_base) = ((x, z), r_top - undercut);
                return Some(SeaStack {
                    center,
                    height,
                    undercut,
                    r_top,
                    r_base,
                    bed_y,
                });
            }
        }
    }
    None
}

/// 判断 `(x, y, z)` 是否属于指定海蚀柱实体（含底部波蚀凹槽内收）。
pub fn seastack_solid_at(st: &SeaStack, s: i64, x: i64, y: i64, z: i64) -> bool {
    let (top, n) = (
        (SEA_LEVEL + st.height).min(MAX_VOLCANO_PEAK),
        (SEA_LEVEL - 1..=SEA_LEVEL + 2).contains(&y),
    );
    y >= st.bed_y - 2
        && y <= top
        && (n || y <= top - 4 + hex_column_step(s, x, z))
        && d2((x, z), st.center) <= (if n { st.r_base } else { st.r_top }).pow(2)
}

/// 使用默认回退方块写入火山海岸地貌，等同 `apply_with_blocks(ctx, None, chunk)`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    apply_with_blocks(ctx, None, chunk);
}

/// 使用可选 `6a` 玄武岩柱方块编号将火山海岸地貌写入 `chunk`。
pub fn apply_with_blocks(ctx: &SurfaceCtx, basalt_col: Option<BlockId>, ch: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, s) = (ch.origin(), ctx.gen.palette, ctx.gen.seed);
    let bas = basalt_col.unwrap_or(p.lava.basalt);
    let (dp, yh) = (p.decor.deep_stone, oy + SIZE - 1);
    let ps = ctx.portals.portals_in(ctx.gen, ox, oz, ox + 15, oz + 15);
    let vols = near_vols(ctx, ox, oz, SIZE);
    let (x0, x1) = chunk_cell_range(ox, CELL_STACK, 32);
    let (z0, z1) = chunk_cell_range(oz, CELL_STACK, 32);
    let sts: Vec<_> = (z0..=z1)
        .flat_map(|z| (x0..=x1).filter_map(move |x| seastack_in_cell(ctx, x, z)))
        .collect();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let r_hit = |a: (i64, i64), r: i64| d2((x, z), a) <= r * r;
            let pv = ps
                .iter()
                .any(|q| r_hit((q.anchor.0, q.anchor.2), i64::from(q.radius)));
            if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 0) || pv {
                continue;
            }
            let base = ctx.gen.height.surface(s, x, z);
            if let Some((v, (cy, cr))) = vols
                .iter()
                .find_map(|v| volcano_column(v, s, x, z, base).map(|c| (v, c)))
            {
                let fl = [p.water, p.lava.source][usize::from(v.is_lava_pool)];
                let ceil = v.rim_y.max(base);
                let cap = [bas, p.lava.glass][usize::from(cr && v.is_lava_pool && cy <= v.fluid_y)];
                for y in oy.max(base.min(cy) - 4)..=yh.min(ceil + 2) {
                    let bl = match (y < cy - 2, y < cy, y == cy, cr && y <= v.fluid_y) {
                        (true, _, _, _) => dp,
                        (_, true, _, _) => bas,
                        (_, _, true, _) => cap,
                        (_, _, _, true) => fl,
                        _ if y <= ceil => p.air,
                        _ => continue,
                    };
                    ch.set(x, y, z, bl);
                }
                continue;
            }
            if is_volc(ctx, x, z) && (SEA_LEVEL - 8..=SEA_LEVEL + 6).contains(&base) {
                let tp = (base + hex_column_step(s, x, z)).min(MAX_VOLCANO_PEAK);
                for y in oy.max(base - 3)..=yh.min(tp) {
                    ch.set(x, y, z, [dp, bas][usize::from(y >= base)]);
                }
            }
            for st in sts.iter().filter(|st| r_hit(st.center, st.r_top + 1)) {
                let tp = (SEA_LEVEL + st.height).min(MAX_VOLCANO_PEAK);
                let rim = d2((x, z), st.center) >= st.r_base.pow(2);
                for y in oy.max(st.bed_y - 2)..=yh.min(tp) {
                    if seastack_solid_at(st, s, x, y, z) {
                        ch.set(x, y, z, [dp, bas][usize::from(rim || y > tp - 4)]);
                    } else if r_hit(st.center, st.r_top)
                        && (SEA_LEVEL - 1..=SEA_LEVEL + 2).contains(&y)
                    {
                        ch.set(x, y, z, [p.air, p.water][usize::from(y <= SEA_LEVEL)]);
                    }
                }
            }
        }
    }
}
