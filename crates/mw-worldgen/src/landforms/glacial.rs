//! 高海拔冰斗、四次方 U 形主谷与受控悬谷瀑布（`version = 2`）。
//!
//! 全程纯整数定点运算，仅在 `CALM_FAR` 外生效，对 `v1` 世界零影响；
//! 受控水体格底面与四周低邻格均以实心岩显式封底，仅唇口保留 1 格溢出通道。

use crate::access::{ChunkAccess, SIZE};
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

const VER: u32 = 2;
/// 冰斗单元边长。
pub const CELL_CIRQUE: i64 = 192;
/// 冰斗最大水平半径。
pub const REACH_CIRQUE: i64 = 40;
/// 悬谷瀑布单元边长。
pub const CELL_HANG: i64 = 128;
/// 悬谷瀑布最大水平半径。
pub const REACH_HANG: i64 = 16;
/// 冰斗站点盐值。
pub const SALT_GLACIAL_CIRQUE: u32 = 0xD40;
/// 冰斗底高盐值。
pub const SALT_GLACIAL_CIRQUE_H: u32 = 0xD41;
/// U 形谷零线盐值（间距 160，幅 100）。
pub const SALT_GLACIAL_UVALLEY: u32 = 0xD42;
/// 冰川谷门控盐值（间距 320，幅 100）。
pub const SALT_GLACIAL_VGATE: u32 = 0xD43;
/// 悬谷支谷参数盐值。
pub const SALT_GLACIAL_HANG: u32 = 0xD44;

/// 构造 `version = 2` U 形谷零线噪声层（间距 160，幅 100）。
pub const fn uvalley_layer() -> Layer {
    Layer::new_versioned(VER, SALT_GLACIAL_UVALLEY, 160, 100)
}
/// 构造 `version = 2` 冰川谷门控噪声层（间距 320，幅 100）。
pub const fn vgate_layer() -> Layer {
    Layer::new_versioned(VER, SALT_GLACIAL_VGATE, 320, 100)
}
/// 由门控值推导 U 形谷半宽（`14..=24`）与最大下切深度（`18..=32`）。
pub fn u_valley_params(vgate: i64) -> (i64, i64) {
    let t = (vgate - 11).clamp(0, 89);
    let hw = 14 + t * 10 / 89;
    (hw, (hw * 3 / 4 + 10 + t * 6 / 89).clamp(18, 32))
}
/// 纯整数四次方 U 形谷下切深度公式。
pub fn quartic_drop(abs_d: i64, half_w: i64, max_d: i64) -> i64 {
    if half_w <= 0 || abs_d >= half_w {
        return 0;
    }
    let u = (abs_d.abs() * 1024 / half_w).clamp(0, 1024);
    let u2 = u * u / 1024;
    max_d * (1024 - u2 * u2 / 1024) / 1024
}

fn is_glacial(ctx: &SurfaceCtx, x: i64, z: i64, r: i64) -> bool {
    let p = ctx.provinces.sample(ctx.gen.seed, x, z);
    calm_weight(x, z) == 1024
        && !ctx.exclusions.excludes_surface(x, z, r)
        && p.province == LandformProvince::GlacialValley
        && p.weight_q10 >= 256
}

/// 计算 `(x, z)` 处 U 形主谷下切后的目标地面高度。
pub fn u_valley_floor(ctx: &SurfaceCtx, x: i64, z: i64) -> Option<i64> {
    let (seed, h) = (ctx.gen.seed, ctx.gen.height.surface(ctx.gen.seed, x, z));
    let gate = vgate_layer().sample(seed, x, z);
    if h < 96 || gate <= 10 || !is_glacial(ctx, x, z, 0) {
        return None;
    }
    let (hw, md) = u_valley_params(gate);
    let drop = quartic_drop(uvalley_layer().sample(seed, x, z).abs(), hw, md);
    (drop > 0).then_some((h - drop).max(SEA_LEVEL + 6))
}

/// 冰斗与冰湖几何描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlacialCirque {
    /// 单元 `(ccx, ccz)` 与中心 `(cx, cz)`。
    pub cell_center: ((i64, i64), (i64, i64)),
    /// 碗半径（`20..=36`）与冰湖半径。
    pub radii: (i64, i64),
    /// 湖底高、高出主谷值（`12..=28`）与圈壁高。
    pub levels: (i64, i64, i64),
    /// 朝下坡 `110°` 缺口 Q8 方向。
    pub open_dir_q8: (i64, i64),
}

/// 计算单元 `(ccx, ccz)` 内的冰斗。
pub fn cirque_in_cell(ctx: &SurfaceCtx, ccx: i64, ccz: i64) -> Option<GlacialCirque> {
    let seed = ctx.gen.seed;
    let h0 = hash2_versioned(VER, seed, SALT_GLACIAL_CIRQUE, ccx, ccz);
    if below(h0, 1000) >= 800 {
        return None;
    }
    let cx = ccx * CELL_CIRQUE + 24 + below(h0.rotate_left(17), 144) as i64;
    let cz = ccz * CELL_CIRQUE + 24 + below(h0.rotate_left(31), 144) as i64;
    let r = 20 + below(h0.rotate_left(45), 17) as i64;
    let bh = ctx.gen.height.surface(seed, cx, cz);
    if bh < 96 || !is_glacial(ctx, cx, cz, r) {
        return None;
    }
    let h1 = hash2_versioned(VER, seed, SALT_GLACIAL_CIRQUE_H, ccx, ccz);
    let gx = ctx.gen.height.surface(seed, cx + 8, cz) - ctx.gen.height.surface(seed, cx - 8, cz);
    let gz = ctx.gen.height.surface(seed, cx, cz + 8) - ctx.gen.height.surface(seed, cx, cz - 8);
    let len = (gx * gx + gz * gz).isqrt();
    let dir = if len > 0 {
        (-gx * 256 / len, -gz * 256 / len)
    } else {
        [(256, 0), (-256, 0), (0, 256), (0, -256)][below(h1.rotate_left(19), 4) as usize]
    };
    let (fy, over) = (
        (bh - 14).clamp(SEA_LEVEL + 16, 210),
        12 + below(h1, 17) as i64,
    );
    let wh = 18 + below(h1.rotate_left(29), 11) as i64;
    Some(GlacialCirque {
        cell_center: ((ccx, ccz), (cx, cz)),
        radii: (r, (r / 2).clamp(10, 18)),
        levels: (fy, over, wh),
        open_dir_q8: dir,
    })
}

/// 受控悬谷瀑布与封闭承水潭描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HangingFall {
    /// 单元 `(hcx, hcz)` 与正交朝向 `(dx, dz)`。
    pub cell_dir: ((i64, i64), (i64, i64)),
    /// 瀑布唇口唯一水源格 `(x, y, z)`。
    pub lip: (i64, i64, i64),
    /// 落差（`18..=40`）与潭面 Y。
    pub heights: (i64, i64),
    /// 承水潭半径（`4..=6`）与水深（`2..=3`）。
    pub pool_rd: (i64, i64),
}

/// 计算单元 `(hcx, hcz)` 内的悬谷瀑布。
pub fn hanging_in_cell(ctx: &SurfaceCtx, hcx: i64, hcz: i64) -> Option<HangingFall> {
    let seed = ctx.gen.seed;
    let h = hash2_versioned(VER, seed, SALT_GLACIAL_HANG, hcx, hcz);
    if below(h, 1000) >= 820 {
        return None;
    }
    let lx = hcx * CELL_HANG + 32 + below(h.rotate_left(13), 64) as i64;
    let lz = hcz * CELL_HANG + 32 + below(h.rotate_left(27), 64) as i64;
    let bh = ctx.gen.height.surface(seed, lx, lz);
    if bh < 96 || !is_glacial(ctx, lx, lz, REACH_HANG) {
        return None;
    }
    let drop = 18 + below(h.rotate_left(37), 23) as i64;
    let (pr, pd) = (
        4 + below(h.rotate_left(47), 3) as i64,
        2 + below(h.rotate_left(53), 2) as i64,
    );
    let py = (bh - 24).clamp(SEA_LEVEL + pd + 2, 232 - drop);
    let dir = [(1, 0), (-1, 0), (0, 1), (0, -1)][below(h.rotate_left(59), 4) as usize];
    Some(HangingFall {
        cell_dir: ((hcx, hcz), dir),
        lip: (lx, py + drop, lz),
        heights: (drop, py),
        pool_rd: (pr, pd),
    })
}

pub(crate) fn in_pool(hf: &HangingFall, a: i64, c: i64) -> bool {
    a >= 1 && (a - 2) * (a - 2) + c * c <= hf.pool_rd.0 * hf.pool_rd.0
}

pub(crate) fn fall_block(hf: &HangingFall, p: &Palette, a: i64, c: i64, y: i64) -> Option<BlockId> {
    let (ly, (_, py), (pr, pd)) = (hf.lip.1, hf.heights, hf.pool_rd);
    let pool = in_pool(hf, a, c);
    let rim = a >= 1
        && !pool
        && [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .any(|(da, dc)| in_pool(hf, a + da, c + dc));
    let stone = ((a == 0 && c.abs() == 1 || a == -1 && c == 0) && y == ly)
        || (a <= 0 && c.abs() <= 3 && y < ly)
        || (a == 0 && c != 0 && c.abs() <= 2 && y <= ly + 1)
        || (a == 0 && c.abs() <= pr + 1 && y <= py)
        || (rim && y <= py);
    if a == 0 && c == 0 && y == ly {
        return Some(p.water);
    }
    if stone {
        return Some(p.stone);
    }
    if pool {
        return Some(if y == py - pd {
            p.stone
        } else if y <= py {
            p.water
        } else {
            p.air
        });
    }
    (a == 1 && c == 0 && y > py && y <= ly).then_some(p.air)
}

fn write_cirque(ctx: &SurfaceCtx, c: &GlacialCirque, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, seed) = (chunk.origin(), ctx.gen.palette, ctx.gen.seed);
    let ((_, (cx, cz)), (rad, lr), (fy, _, wh)) = (c.cell_center, c.radii, c.levels);
    for z in oz.max(cz - rad - 3)..=(oz + SIZE - 1).min(cz + rad + 3) {
        for x in ox.max(cx - rad - 3)..=(ox + SIZE - 1).min(cx + rad + 3) {
            let (dx, dz) = (x - cx, z - cz);
            let d = (dx * dx + dz * dz).isqrt();
            if d > rad + 3 {
                continue;
            }
            let dot = (dx * c.open_dir_q8.0 + dz * c.open_dir_q8.1) * 4 / d.max(1);
            let top = if d > lr + 2 && dot >= 587 {
                fy
            } else if d <= lr {
                fy + 1
            } else if d <= lr + 2 {
                fy + 2
            } else {
                let u = ((d - lr - 2) * 1024 / (rad - lr).max(1)).clamp(0, 1024);
                fy + 2 + wh * u * u / (1024 * 1024)
            };
            let hi = (oy + SIZE - 1).min(top.max(ctx.gen.height.surface(seed, x, z) + 2));
            for y in oy.max(fy - 2)..=hi {
                let b = if d <= lr {
                    [p.stone, p.decor.permafrost, p.decor.ice]
                        .get((y - fy + 1).max(0) as usize)
                        .copied()
                        .unwrap_or(p.air)
                } else if y > top {
                    p.air
                } else if y < top || (d <= lr + 2 && y <= fy + 2) {
                    p.stone
                } else {
                    p.decor.permafrost
                };
                chunk.set(x, y, z, b);
            }
        }
    }
}

/// 将覆盖当前区块的 U 形谷、冰斗冰湖与受控悬谷瀑布写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, seed) = (chunk.origin(), ctx.gen.palette, ctx.gen.seed);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            if let Some(fy) = u_valley_floor(ctx, x, z) {
                chunk.set(x, fy, z, p.stone);
                for y in
                    oy.max(fy + 1)..=(oy + SIZE - 1).min(ctx.gen.height.surface(seed, x, z) + 2)
                {
                    chunk.set(x, y, z, p.air);
                }
            }
        }
    }
    let ((cx0, cx1), (cz0, cz1)) = (
        chunk_cell_range(ox, CELL_CIRQUE, REACH_CIRQUE),
        chunk_cell_range(oz, CELL_CIRQUE, REACH_CIRQUE),
    );
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            if let Some(c) = cirque_in_cell(ctx, cx, cz) {
                write_cirque(ctx, &c, chunk);
            }
        }
    }
    let ((hx0, hx1), (hz0, hz1)) = (
        chunk_cell_range(ox, CELL_HANG, REACH_HANG),
        chunk_cell_range(oz, CELL_HANG, REACH_HANG),
    );
    for hz in hz0..=hz1 {
        for hx in hx0..=hx1 {
            let Some(hf) = hanging_in_cell(ctx, hx, hz) else {
                continue;
            };
            let ((_, dir), (lx, ly, lz), (_, py), (pr, pd)) =
                (hf.cell_dir, hf.lip, hf.heights, hf.pool_rd);
            for z in oz.max(lz - pr - 4)..=(oz + SIZE - 1).min(lz + pr + 4) {
                for x in ox.max(lx - pr - 4)..=(ox + SIZE - 1).min(lx + pr + 4) {
                    let (a, c) = (
                        (x - lx) * dir.0 + (z - lz) * dir.1,
                        (x - lx) * (-dir.1) + (z - lz) * dir.0,
                    );
                    if (-8..=pr + 3).contains(&a) && c.abs() <= pr + 2 {
                        for y in oy.max(py - pd)..=(oy + SIZE - 1).min(ly + 4) {
                            if let Some(b) = fall_block(&hf, p, a, c, y) {
                                chunk.set(x, y, z, b);
                            }
                        }
                    }
                }
            }
        }
    }
}
