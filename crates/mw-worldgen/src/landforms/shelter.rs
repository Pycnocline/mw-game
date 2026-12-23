//! 断崖岩厦（天然遮雨营地）雕刻模块。
//!
//! 仅在陡崖（`slope >= 4`）且靠近水面或谷底（`<= 16` 格）处触发，
//! 沿陡降反方向 `dir_q8` 向岩壁内雕刻扁椭球洞穴，并硬性保留至少 4 格实心岩顶盖。

use crate::access::{ChunkAccess, SIZE};
use crate::hash::{below, hash2_versioned};
use crate::landforms::karst::surface_with_karst;
use crate::landforms::{chunk_cell_range, is_falling};
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

const SHELTER_VERSION: u32 = 2;
/// 岩厦网格单元边长。
pub const CELL_SHELTER: i64 = 64;
/// 单处岩厦相对锚点的最大水平影响半径。
pub const REACH_SHELTER: i64 = 16;
const MIN_SLOPE: i64 = 4;
const MAX_VALLEY_DIST: i64 = 16;
/// 岩厦顶部必须保留的最小实心岩盖厚度。
pub const MIN_ROOF_THICKNESS: i64 = 4;
const SHELTER_PERMILLE: u64 = 850;

/// `CELL_SHELTER = 64` 岩厦门控与位置盐值。
pub const SALT_SHELTER_CELL: u32 = 0xD1C;
/// 宽 `w ∈ [6, 12]`、高 `h ∈ [5, 11]`、深 `d ∈ [4, 8]` 岩厦形状盐值。
pub const SALT_SHELTER_SHAPE: u32 = 0xD1D;

/// 一处断崖岩厦的确定性几何描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CliffShelter {
    /// 所属网格单元坐标 `(scx, scz)`。
    pub cell: (i64, i64),
    /// 岩厦开口锚点 `(x, floor_y, z)`。
    pub anchor: (i64, i64, i64),
    /// 指向岩壁内部（陡降反方向）的 Q8 单位方向 `(dx_q8, dz_q8)`。
    pub dir_q8: (i64, i64),
    /// 岩厦宽度（`6..=12`）。
    pub width: i64,
    /// 岩厦高度（`5..=11`）。
    pub height: i64,
    /// 岩厦切入深度（`4..=8`）。
    pub depth: i64,
    /// 锚点处测得的局部最大坡度（`>= 4`）。
    pub slope: i64,
}

impl CliffShelter {
    /// 判断 `(x, y, z)` 是否落入扁椭球内部（不含顶盖保护与底面限制）。
    pub fn in_ellipsoid(&self, x: i64, y: i64, z: i64) -> bool {
        let (ax, floor_y, az) = self.anchor;
        let (dx, dz) = (x - ax, z - az);
        let along = (dx * self.dir_q8.0 + dz * self.dir_q8.1).div_euclid(256);
        let across = (dx * (-self.dir_q8.1) + dz * self.dir_q8.0).div_euclid(256);
        let (rw, rh, d) = (
            (self.width / 2).max(2),
            (self.height / 2).max(2),
            self.depth.max(3),
        );
        let rel_y = y - (floor_y + 1);
        if rel_y < 0 || rel_y > self.height || along < -rw || along > d {
            return false;
        }
        let a_eff = if along < 0 { along / 2 } else { along };
        let cy = rel_y - rh;
        let lhs = a_eff * a_eff * rw * rw * rh * rh
            + across * across * d * d * rh * rh
            + cy * cy * d * d * rw * rw;
        lhs <= d * d * rw * rw * rh * rh
    }

    /// 判断 `(x, z)` 是否位于岩厦平整营地底面投影内。
    pub fn in_floor(&self, x: i64, z: i64) -> bool {
        let (ax, _, az) = self.anchor;
        let (dx, dz) = (x - ax, z - az);
        let along = (dx * self.dir_q8.0 + dz * self.dir_q8.1).div_euclid(256);
        let across = (dx * (-self.dir_q8.1) + dz * self.dir_q8.0).div_euclid(256);
        let (rw, d) = ((self.width / 2).max(2), self.depth.max(3));
        along >= 0
            && along <= d
            && along * along * rw * rw + across * across * d * d <= d * d * rw * rw
    }
}

fn cliff_probe(ctx: &SurfaceCtx, x: i64, z: i64) -> Option<(i64, (i64, i64), i64)> {
    let h_c = surface_with_karst(ctx, x, z);
    let slope = (surface_with_karst(ctx, x + 1, z) - surface_with_karst(ctx, x - 1, z))
        .abs()
        .max((surface_with_karst(ctx, x, z + 1) - surface_with_karst(ctx, x, z - 1)).abs());
    if slope < MIN_SLOPE {
        return None;
    }
    let gx = surface_with_karst(ctx, x + 2, z) - surface_with_karst(ctx, x - 2, z);
    let gz = surface_with_karst(ctx, x, z + 2) - surface_with_karst(ctx, x, z - 2);
    let len = (gx * gx + gz * gz).isqrt();
    if len == 0 {
        return None;
    }
    let dir_q8 = (gx * 256 / len, gz * 256 / len);
    let out_h = surface_with_karst(ctx, x - dir_q8.0 * 2 / 256, z - dir_q8.1 * 2 / 256);
    if out_h < SEA_LEVEL
        || (out_h.max(SEA_LEVEL) - SEA_LEVEL) > MAX_VALLEY_DIST && (h_c - out_h) > MAX_VALLEY_DIST
    {
        return None;
    }
    let floor_y = out_h.max(SEA_LEVEL + 1);
    if (floor_y - SEA_LEVEL).abs() > MAX_VALLEY_DIST && (floor_y - out_h).abs() > MAX_VALLEY_DIST {
        return None;
    }
    Some((slope, dir_q8, floor_y))
}

/// 在 `(scx, scz)` 单元内寻找满足陡崖与顶盖约束的断崖岩厦。
pub fn shelter_in_cell(ctx: &SurfaceCtx, scx: i64, scz: i64) -> Option<CliffShelter> {
    let seed = ctx.gen.seed;
    let h_cell = hash2_versioned(SHELTER_VERSION, seed, SALT_SHELTER_CELL, scx, scz);
    if below(h_cell, 1000) >= SHELTER_PERMILLE {
        return None;
    }
    let h_shape = hash2_versioned(SHELTER_VERSION, seed, SALT_SHELTER_SHAPE, scx, scz);
    let width = 6 + below(h_shape, 7) as i64;
    let height = 5 + below(h_shape.rotate_left(16), 7) as i64;
    let depth = 4 + below(h_shape.rotate_left(32), 5) as i64;
    let sx = scx * CELL_SHELTER + 12 + below(h_cell.rotate_left(17), 40) as i64;
    let sz = scz * CELL_SHELTER + 12 + below(h_cell.rotate_left(31), 40) as i64;
    for oz in (-16..=16_i64).step_by(4) {
        for ox in (-16..=16_i64).step_by(4) {
            let (x, z) = (sx + ox, sz + oz);
            if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, REACH_SHELTER) {
                continue;
            }
            if ctx.provinces.sample(seed, x, z).province == LandformProvince::Standard {
                continue;
            }
            let Some((slope, dir_q8, floor_y)) = cliff_probe(ctx, x, z) else {
                continue;
            };
            let roof_top = surface_with_karst(ctx, x + dir_q8.0 * 3 / 256, z + dir_q8.1 * 3 / 256);
            if roof_top - MIN_ROOF_THICKNESS < floor_y + 3 {
                continue;
            }
            return Some(CliffShelter {
                cell: (scx, scz),
                anchor: (x, floor_y, z),
                dir_q8,
                width,
                height,
                depth,
                slope,
            });
        }
    }
    None
}

/// 将覆盖当前区块的断崖岩厦雕刻入 `chunk`（强制保留 `>= 4` 格实心岩顶盖）。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let p = ctx.gen.palette;
    let (cx0, cx1) = chunk_cell_range(ox, CELL_SHELTER, REACH_SHELTER);
    let (cz0, cz1) = chunk_cell_range(oz, CELL_SHELTER, REACH_SHELTER);
    for scz in cz0..=cz1 {
        for scx in cx0..=cx1 {
            let Some(sh) = shelter_in_cell(ctx, scx, scz) else {
                continue;
            };
            let floor_y = sh.anchor.1;
            if oy > floor_y + sh.height + MIN_ROOF_THICKNESS || oy + SIZE <= floor_y {
                continue;
            }
            let y_mid = floor_y + 1 + (sh.height / 2).max(2);
            for z in oz.max(sh.anchor.2 - REACH_SHELTER)
                ..=(oz + SIZE - 1).min(sh.anchor.2 + REACH_SHELTER)
            {
                for x in ox.max(sh.anchor.0 - REACH_SHELTER)
                    ..=(ox + SIZE - 1).min(sh.anchor.0 + REACH_SHELTER)
                {
                    if !sh.in_floor(x, z) && !sh.in_ellipsoid(x, y_mid, z) {
                        continue;
                    }
                    let col_top = surface_with_karst(ctx, x, z);
                    let roof_limit = col_top - MIN_ROOF_THICKNESS;
                    if sh.in_floor(x, z) && (oy..oy + SIZE).contains(&floor_y) {
                        chunk.set(x, floor_y, z, p.stone);
                    }
                    if roof_limit < floor_y + 1 {
                        continue;
                    }
                    for y in oy.max(floor_y + 1)
                        ..=(oy + SIZE - 1).min(roof_limit).min(floor_y + sh.height)
                    {
                        if sh.in_ellipsoid(x, y, z) {
                            chunk.set(x, y, z, p.air);
                        }
                    }
                    let cap_hi = (oy + SIZE - 1).min(col_top);
                    for y in oy.max(floor_y + 1)..=cap_hi {
                        if chunk.get(x, y, z).is_some_and(|b| is_falling(p, b))
                            && (1..=MIN_ROOF_THICKNESS).any(|k| sh.in_ellipsoid(x, y - k, z))
                        {
                            chunk.set(x, y, z, p.decor.limestone);
                        }
                    }
                }
            }
        }
    }
}
