//! 风蚀雅丹长垄与顶盖石林（蘑菇岩）生成模块。
//!
//! 全部采样显式使用 `version = 2` 与纯整数运算，避开原点平缓区、遗迹掩码与红崖台地省。
//! 顶盖石林硬帽与悬挑底面严禁出现重力下落方块。

use crate::access::{ChunkAccess, SIZE};
use crate::hash::{below, hash2_versioned};
use crate::landforms::{chunk_cell_range, is_falling};
use crate::lattice::Layer;
use crate::palette::BlockId;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

/// 顶盖石林网格单元边长。
pub const CELL_HOODOO: i64 = 48;
/// 单柱顶盖石林最大水平影响半径。
pub const REACH_HOODOO: i64 = 8;
/// 区域 8 方位风场角盐值（间距 512）。
pub const SALT_YARDANG_WIND: u32 = 0xD2C;
/// 各向异性垄脊噪声盐值（间距 28，幅 100）。
pub const SALT_YARDANG_RIDGE: u32 = 0xD2D;
/// 雅丹门控噪声盐值（间距 192，幅 100）。
pub const SALT_YARDANG_GATE: u32 = 0xD2E;
/// `CELL_HOODOO = 48` 顶盖石柱位置与门控盐值。
pub const SALT_HOODOO_CELL: u32 = 0xD30;
/// 顶盖石柱总高 `10..=22` 与各段半径参数盐值。
pub const SALT_HOODOO_SHAPE: u32 = 0xD31;

/// 8 方位风向定点数查找表（Q8 单位向量）。
#[rustfmt::skip]
pub const WIND_LUT: [(i64, i64); 8] = [
    (256, 0), (181, 181), (0, 256), (-181, 181),
    (-256, 0), (-181, -181), (0, -256), (181, -181),
];

const L_GATE: Layer = Layer::new_versioned(2, SALT_YARDANG_GATE, 192, 100);
const L_RIDGE: Layer = Layer::new_versioned(2, SALT_YARDANG_RIDGE, 28, 100);
const MIN_Y: i64 = SEA_LEVEL - 2;
const MAX_Y: i64 = 240;

/// 单柱顶盖石林（蘑菇岩）的确定性几何描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hoodoo {
    /// 所属网格单元坐标 `(hcx, hcz)`。
    pub cell: (i64, i64),
    /// 柱芯世界 X 坐标。
    pub cx: i64,
    /// 柱芯世界 Z 坐标。
    pub cz: i64,
    /// 柱脚基准地面高度。
    pub base: i64,
    /// 柱总高度（`10..=22`）。
    pub height: i64,
    /// 底座半径（`dy <= 4`，`3..=4`）。
    pub r_base: i64,
    /// 软岩颈部半径（`dy ∈ 5..=h-4`，`1..=2`）。
    pub r_neck: i64,
    /// 硬帽顶盖半径（`dy ∈ h-3..=h`，`3..=5`）。
    pub r_cap: i64,
}

impl Hoodoo {
    /// 返回指定相对高度 `dy` 处的截面半径。
    pub const fn radius_at(&self, dy: i64) -> Option<i64> {
        if dy < 0 || dy > self.height {
            None
        } else if dy <= 4 {
            Some(self.r_base)
        } else if dy <= self.height - 4 {
            Some(self.r_neck)
        } else {
            Some(self.r_cap)
        }
    }

    /// 判断体素 `(x, y, z)` 是否落在顶盖石柱内部。
    pub fn solid_at(&self, x: i64, y: i64, z: i64) -> bool {
        let Some(r) = self.radius_at(y - self.base) else {
            return false;
        };
        let (dx, dz) = (x - self.cx, z - self.cz);
        dx * dx + dz * dz <= r * r
    }
}

/// 返回 `(x, z)` 所在风场区块的 Q8 风向向量 `(c, s)`。
pub fn wind_dir(seed: i64, x: i64, z: i64) -> (i64, i64) {
    let h = hash2_versioned(
        2,
        seed,
        SALT_YARDANG_WIND,
        x.div_euclid(512),
        z.div_euclid(512),
    );
    WIND_LUT[below(h, 8) as usize]
}

/// 按风向 `(c, s)` 旋转并 4:1 压缩坐标为 `(u, v)`。
pub const fn rotate_uv(x: i64, z: i64, c: i64, s: i64) -> (i64, i64) {
    ((x * c + z * s) / 1024, (-x * s + z * c) / 256)
}

/// 计算 `(x, z)` 处的雅丹长垄抬升高度（`0..=22`）与走廊地面方块。
pub fn ridge_height(ctx: &SurfaceCtx, x: i64, z: i64) -> Option<(i64, BlockId)> {
    let seed = ctx.gen.seed;
    let prov = ctx.provinces.sample(seed, x, z);
    if calm_weight(x, z) == 0
        || ctx.exclusions.excludes_surface(x, z, 1)
        || prov.province != LandformProvince::YardangField
        || prov.weight_q10 == 0
    {
        return None;
    }
    let gate = L_GATE.sample(seed, x, z);
    if gate <= 10 {
        return None;
    }
    let (c, s) = wind_dir(seed, x, z);
    let (u, v) = rotate_uv(x, z, c, s);
    let ridge = (100 - L_RIDGE.sample(seed, u, v).abs()).max(0);
    let raw_dh = ((ridge - 72).max(0) * 22 / 28).min(22);
    let dh = (raw_dh * ((gate - 10) * 1024 / 90).clamp(0, 1024) / 1024) * prov.weight_q10 / 1024;
    let p = ctx.gen.palette;
    Some((dh, if gate > 50 { p.decor.clay } else { p.gravel }))
}

/// 计算 `(hcx, hcz)` 单元内的顶盖石林；不满足省域/避让条件时返回 `None`。
pub fn hoodoo_in_cell(ctx: &SurfaceCtx, hcx: i64, hcz: i64) -> Option<Hoodoo> {
    let seed = ctx.gen.seed;
    let hc = hash2_versioned(2, seed, SALT_HOODOO_CELL, hcx, hcz);
    if below(hc, 1000) >= 720 {
        return None;
    }
    let cx = hcx * CELL_HOODOO + REACH_HOODOO + below(hc.rotate_left(17), 32) as i64;
    let cz = hcz * CELL_HOODOO + REACH_HOODOO + below(hc.rotate_left(31), 32) as i64;
    let prov = ctx.provinces.sample(seed, cx, cz);
    if calm_weight(cx, cz) == 0
        || ctx.exclusions.excludes_surface(cx, cz, REACH_HOODOO)
        || prov.province != LandformProvince::YardangField
        || prov.weight_q10 < 128
    {
        return None;
    }
    let base = ctx.gen.height.surface(seed, cx, cz);
    let hs = hash2_versioned(2, seed, SALT_HOODOO_SHAPE, hcx, hcz);
    let height = 10 + below(hs, 13) as i64;
    if base < MIN_Y || base + height > MAX_Y {
        return None;
    }
    let r_base = 3 + below(hs.rotate_left(16), 2) as i64;
    let r_neck = 1 + below(hs.rotate_left(24), 2) as i64;
    let r_cap = (r_neck + 2)
        .max(3 + below(hs.rotate_left(32), 3) as i64)
        .min(5);
    Some(Hoodoo {
        cell: (hcx, hcz),
        cx,
        cz,
        base,
        height,
        r_base,
        r_neck,
        r_cap,
    })
}

/// 将覆盖当前区块的雅丹长垄、低洼走廊与顶盖石林写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (p, seed) = (ctx.gen.palette, ctx.gen.seed);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let Some((dh, corr)) = ridge_height(ctx, x, z) else {
                continue;
            };
            let base = ctx.gen.height.surface(seed, x, z);
            let top = (base + dh).min(MAX_Y);
            if base < MIN_Y || oy > top || oy + SIZE <= base {
                continue;
            }
            for y in oy.max(base)..=(oy + SIZE - 1).min(top) {
                let b = if dh == 0 {
                    corr
                } else if y != top && (y - base).rem_euclid(5) == 0 {
                    p.decor.clay
                } else {
                    p.decor.sandstone
                };
                chunk.set(x, y, z, b);
            }
        }
    }
    let (cx0, cx1) = chunk_cell_range(ox, CELL_HOODOO, REACH_HOODOO);
    let (cz0, cz1) = chunk_cell_range(oz, CELL_HOODOO, REACH_HOODOO);
    for hcz in cz0..=cz1 {
        for hcx in cx0..=cx1 {
            let Some(hd) = hoodoo_in_cell(ctx, hcx, hcz) else {
                continue;
            };
            if oy > hd.base + hd.height || oy + SIZE <= hd.base {
                continue;
            }
            for z in oz.max(hd.cz - hd.r_cap)..=(oz + SIZE - 1).min(hd.cz + hd.r_cap) {
                for x in ox.max(hd.cx - hd.r_cap)..=(ox + SIZE - 1).min(hd.cx + hd.r_cap) {
                    for y in oy.max(hd.base)..=(oy + SIZE - 1).min(hd.base + hd.height) {
                        if hd.solid_at(x, y, z) {
                            let neck = (5..=hd.height - 4).contains(&(y - hd.base));
                            let b = if neck {
                                p.decor.clay
                            } else {
                                p.decor.sandstone
                            };
                            debug_assert!(!is_falling(p, b));
                            chunk.set(x, y, z, b);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{digest, Slab};
    use crate::generator::WorldGen;
    use crate::palette::Palette;
    use crate::portals::NoPortals;
    use crate::province::LayeredProvinces;
    use crate::surface_ctx::NoExclusion;
    use mw_world::Coord;
    use mw_world::{ChunkPos, Registry, AIR};

    #[test]
    fn yardang_aspect_ratio_hoodoo_cap_and_determinism() {
        let pal = Palette::register(&mut Registry::new()).unwrap();
        let (gen, provs) = (
            WorldGen::standard(42, pal.clone()),
            LayeredProvinces::default(),
        );
        let gctx = gen.ctx();
        let ctx = SurfaceCtx {
            gen: &gctx,
            provinces: &provs,
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        assert!(ridge_height(&ctx, 0, 0).is_none());
        let hd = (-40..=40)
            .flat_map(|z| (-40..=40).map(move |x| (x, z)))
            .find_map(|(x, z)| hoodoo_in_cell(&ctx, x, z))
            .expect("应找到顶盖石林");
        assert!((10..=22).contains(&hd.height) && hd.r_cap > hd.r_neck);
        let dir_span = |x: i64, z: i64, dx: i64, dz: i64, s: i64| {
            (1..=120)
                .take_while(|&k| {
                    ridge_height(&ctx, x + s * dx * k / 256, z + s * dz * k / 256)
                        .is_some_and(|(h, _)| h > 0)
                })
                .count() as i64
        };
        let mut ratio = 0_i64;
        for z in (-1500..=1500).step_by(8) {
            for x in (-1500..=1500).step_by(8) {
                if ridge_height(&ctx, x, z).is_some_and(|(h, _)| h >= 8) {
                    let (c, s) = wind_dir(42, x, z);
                    let al = 1 + dir_span(x, z, c, s, 1) + dir_span(x, z, c, s, -1);
                    let cr = (1 + dir_span(x, z, -s, c, 1) + dir_span(x, z, -s, c, -1)).max(1);
                    ratio = ratio.max(al * 10 / cr);
                }
            }
        }
        assert!(ratio >= 25, "ratio={ratio}");
        let p = ChunkPos::new(
            (hd.cx >> 4) as Coord,
            ((hd.base + hd.height - 2) >> 4) as Coord,
            (hd.cz >> 4) as Coord,
        );
        let (mut a, mut b) = (Slab::new(p, AIR), Slab::new(p, AIR));
        apply(&ctx, &mut a);
        let _ = hoodoo_in_cell(&ctx, hd.cell.0 + 1, hd.cell.1);
        apply(&ctx, &mut b);
        assert_eq!(digest(&a.chunk), digest(&b.chunk));
        let (ox, oy, oz) = a.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy..oy + SIZE {
                    if hd.solid_at(x, y, z) && !hd.solid_at(x, y - 1, z) {
                        assert!(!is_falling(&pal, a.get(x, y, z).unwrap_or(AIR)));
                    }
                }
            }
        }
    }
}
