//! 层状红崖台地、倒石堆与 3D 悬挑一线天窄峡生成模块。
//!
//! 全部采样显式使用 `version = 2` 与纯整数定点运算，避开原点平缓区与遗迹掩码。
//! 台地顶面铺 `red_sand` 且正下方必为 `sandstone`；悬挑壁严禁写入重力下落方块。

use crate::access::{ChunkAccess, SIZE};
use crate::envelope::ColumnEnvelope;
use crate::landforms::is_falling;
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;

/// 红崖台地每级台阶高度。
pub const MESA_STEP: i64 = 14;
/// 台地范围噪声盐值（间距 160，幅 100）。
pub const SALT_MESA_MASK: u32 = 0xD20;
/// 红崖条带扰动噪声盐值（间距 32，幅 100）。
pub const SALT_MESA_DETAIL: u32 = 0xD21;
/// 一线天零线噪声盐值（间距 96，幅 100）。
pub const SALT_SLOT_LINE: u32 = 0xD24;
/// 一线天窄峡门控噪声盐值（间距 224，幅 100）。
pub const SALT_SLOT_GATE: u32 = 0xD25;
/// 一线天域扭曲 X 偏移盐值（间距 48，幅 14）。
pub const SALT_SLOT_WARP_X: u32 = 0xD26;
/// 一线天域扭曲 Z 偏移盐值（间距 48，幅 14）。
pub const SALT_SLOT_WARP_Z: u32 = 0xD27;
/// 一线天峡谷深度调制盐值（间距 64，幅 100）。
pub const SALT_SLOT_DEPTH: u32 = 0xD28;
/// 一线天 3D 悬挑节理内切盐值（间距 16，幅 100）。
pub const SALT_SLOT_UNDERCUT: u32 = 0xD29;

const L_MASK: Layer = Layer::new_versioned(2, SALT_MESA_MASK, 160, 100);
const L_DETAIL: Layer = Layer::new_versioned(2, SALT_MESA_DETAIL, 32, 100);
const L_LINE: Layer = Layer::new_versioned(2, SALT_SLOT_LINE, 96, 100);
const L_GATE: Layer = Layer::new_versioned(2, SALT_SLOT_GATE, 224, 100);
const L_WARP_X: Layer = Layer::new_versioned(2, SALT_SLOT_WARP_X, 48, 14);
const L_WARP_Z: Layer = Layer::new_versioned(2, SALT_SLOT_WARP_Z, 48, 14);
const L_DEPTH: Layer = Layer::new_versioned(2, SALT_SLOT_DEPTH, 64, 100);
const L_UNDERCUT: Layer = Layer::new_versioned(2, SALT_SLOT_UNDERCUT, 16, 100);

const BAND: i64 = 30;
const RAMP: i64 = 9;
const DATUM: i64 = SEA_LEVEL + 10;
const MAX_Y: i64 = 240;

/// 单列红崖台地与一线天几何查询结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MesaColumn {
    /// 基础地表高度。
    pub base_h: i64,
    /// 台地目标表面高度。
    pub top_h: i64,
    /// 台地范围噪声原始值（`> 10` 有效）。
    pub mask: i64,
    /// 红崖条带扰动噪声值。
    pub detail: i64,
    /// 一线天零线距离 `|slot_line(x + wx, z + wz)|`。
    pub slot_dist: i64,
    /// 一线天有效槽底高度（`None` 表示此处无窄峡门控）。
    pub slot_floor: Option<i64>,
    /// 一线天底半宽（`2..=3`）。
    pub w_bot: i64,
}

/// 三级阶梯台地高度计算（平顶占 70%，斜坡占 30%）。
pub fn terraced_target(base_h: i64, mask: i64) -> i64 {
    if mask <= 10 {
        return base_h;
    }
    let t = (mask - 10).min(BAND * 3);
    let tier = (t / BAND).min(2);
    let u = t - tier * BAND;
    if tier == 0 {
        let t1 = base_h.max(DATUM + MESA_STEP);
        return if u < RAMP {
            base_h + (t1 - base_h) * u / RAMP
        } else {
            t1
        };
    }
    let lo = DATUM + tier * MESA_STEP;
    let hi = if u < RAMP {
        lo + MESA_STEP * u / RAMP
    } else {
        lo + MESA_STEP
    };
    base_h.max(hi).min(MAX_Y)
}

/// 将 `SALT_SLOT_UNDERCUT` 原始值映射为 `0..=2` 的悬挑内切量。
pub const fn undercut_amount(raw: i64) -> i64 {
    if raw > 25 {
        2
    } else if raw > -25 {
        1
    } else {
        0
    }
}

/// 计算窄峡在相对槽底高度 `y_rel` 处的有效半宽。
pub fn slot_half_width(w_bot: i64, y_rel: i64, depth: i64, undercut: i64) -> i64 {
    if depth <= 0 {
        return w_bot;
    }
    (w_bot + (y_rel.max(0) * 2) / depth - undercut.clamp(0, 2)).max(1)
}

/// 返回红崖壁体条带方块（全部为非重力实心岩）。
pub fn strata_block(p: &Palette, y: i64, detail: i64) -> BlockId {
    match (y + detail / 25).rem_euclid(9) {
        0 | 1 => p.decor.clay,
        5 => p.stone,
        8 => p.decor.limestone,
        _ => p.decor.sandstone,
    }
}

/// 查询 `(x, z)` 列的红崖台地与一线天几何信息。
pub fn mesa_column_at(ctx: &SurfaceCtx, x: i64, z: i64) -> Option<MesaColumn> {
    if calm_weight(x, z) == 0 || ctx.exclusions.excludes_surface(x, z, 2) {
        return None;
    }
    let seed = ctx.gen.seed;
    let prov = ctx.provinces.sample(seed, x, z);
    if prov.province != LandformProvince::MesaSlot || prov.weight_q10 == 0 {
        return None;
    }
    let base_h = ctx.gen.height.surface(seed, x, z);
    let mask = L_MASK.sample(seed, x, z);
    if base_h < SEA_LEVEL - 6 || mask <= 10 {
        return None;
    }
    let blend = (prov.weight_q10 * 2).min(1024);
    let top_h = (base_h + (terraced_target(base_h, mask) - base_h) * blend / 1024).min(MAX_Y);
    let detail = L_DETAIL.sample(seed, x, z);
    let (wx, wz) = (L_WARP_X.sample(seed, x, z), L_WARP_Z.sample(seed, x, z));
    let slot_dist = L_LINE.sample(seed, x + wx, z + wz).abs();
    let dn = L_DEPTH.sample(seed, x, z);
    let raw_d = 28 + (dn + 100) * 27 / 200;
    let w_bot = (2 + (dn + 100) / 100).clamp(2, 3);
    let slot_floor = (L_GATE.sample(seed, x, z) > 35 && blend == 1024)
        .then(|| (top_h - raw_d).max(SEA_LEVEL - 2))
        .filter(|&f| top_h - f >= 28);
    Some(MesaColumn {
        base_h,
        top_h,
        mask,
        detail,
        slot_dist,
        slot_floor,
        w_bot,
    })
}

/// 当 `(x, z)` 处于一线天槽底带（`d <= w_bot + 1`）时，写入 [`ColumnEnvelope::carve_hint`]。
pub fn apply_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    if let Some(c) = mesa_column_at(ctx, x, z) {
        if let Some(yf) = c.slot_floor.filter(|_| c.slot_dist <= c.w_bot + 1) {
            env.carve_hint = Some(env.carve_hint.map_or(yf, |old| old.min(yf)));
        }
    }
}

fn is_carved(seed: i64, c: &MesaColumn, x: i64, y: i64, z: i64) -> bool {
    let Some(f) = c.slot_floor.filter(|&f| y > f && y <= c.top_h) else {
        return false;
    };
    let uc = undercut_amount(L_UNDERCUT.sample3(seed, x, y, z));
    c.slot_dist <= slot_half_width(c.w_bot, y - f, c.top_h - f, uc)
}

/// 将覆盖当前区块的层状红崖台地、倒石堆与 3D 悬挑一线天写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let (p, seed) = (ctx.gen.palette, ctx.gen.seed);
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let Some(c) = mesa_column_at(ctx, x, z) else {
                continue;
            };
            let y_min = c.slot_floor.unwrap_or(c.base_h).min(c.base_h);
            if oy > c.top_h || oy + SIZE <= y_min {
                continue;
            }
            let flat = c.mask >= 10 + RAMP;
            for y in oy.max(y_min)..=(oy + SIZE - 1).min(c.top_h) {
                if is_carved(seed, &c, x, y, z) {
                    chunk.set(x, y, z, p.air);
                    continue;
                }
                let ov = y > y_min && is_carved(seed, &c, x, y - 1, z);
                let raw = strata_block(p, y, c.detail);
                let b = if y == c.top_h && flat && !ov {
                    p.red_sand
                } else if (y == c.top_h - 1 && flat)
                    || (c.slot_floor == Some(y) && c.slot_dist <= c.w_bot + 2)
                    || (ov && is_falling(p, raw))
                {
                    p.decor.sandstone
                } else {
                    raw
                };
                chunk.set(x, y, z, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{digest, Slab};
    use crate::envelope::column_envelope;
    use crate::generator::WorldGen;
    use crate::portals::NoPortals;
    use crate::province::LayeredProvinces;
    use crate::surface_ctx::NoExclusion;
    use mw_world::Coord;
    use mw_world::{ChunkPos, Registry, AIR};

    fn pos_at(x: i64, y: i64, z: i64) -> ChunkPos {
        ChunkPos::new(
            x.div_euclid(16) as Coord,
            y.div_euclid(16) as Coord,
            z.div_euclid(16) as Coord,
        )
    }

    #[test]
    fn mesa_flat_top_slot_overhang_and_determinism() {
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
        assert!(mesa_column_at(&ctx, 0, 0).is_none());
        let (mut best, mut ov, mut slot) = (0_i64, false, None);
        for z in (-1500..=1500).step_by(4) {
            let (mut run, mut last) = (0_i64, None);
            for x in -1500..=1500 {
                let Some(c) = mesa_column_at(&ctx, x, z) else {
                    (run, last) = (0, None);
                    continue;
                };
                run = if last.is_some_and(|h: i64| (h - c.top_h).abs() <= 1) {
                    run + 1
                } else {
                    1
                };
                last = Some(c.top_h);
                best = best.max(run);
                if let Some(f) = c.slot_floor.filter(|_| c.slot_dist <= c.w_bot + 1) {
                    slot = slot.or(Some((x, z, c)));
                    let d = c.top_h - f;
                    let w = |dy| {
                        slot_half_width(
                            c.w_bot,
                            dy,
                            d,
                            undercut_amount(L_UNDERCUT.sample3(42, x, f + dy, z)),
                        )
                    };
                    ov |= (d - 4..d).map(w).min() < (1..=4).map(w).max();
                }
            }
        }
        assert!(best >= 40 && ov, "flat={best} ov={ov}");
        let (sx, sz, sc) = slot.expect("应存在一线天");
        let mut env = column_envelope(&gctx, sx, sz);
        apply_envelope(&ctx, sx, sz, &mut env);
        assert_eq!(env.carve_hint, sc.slot_floor);
        let p = pos_at(sx, sc.top_h - 4, sz);
        let (mut a, mut b) = (Slab::new(p, AIR), Slab::new(p, AIR));
        apply(&ctx, &mut a);
        let _ = mesa_column_at(&ctx, sx + 97, sz - 43);
        apply(&ctx, &mut b);
        assert_eq!(digest(&a.chunk), digest(&b.chunk));
        let (ox, oy, oz) = a.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy + 1..oy + SIZE {
                    let cur = a.get(x, y, z).unwrap_or(AIR);
                    assert!(a.get(x, y - 1, z) != Some(AIR) || !is_falling(&pal, cur));
                    assert!(cur != pal.red_sand || a.get(x, y - 1, z) == Some(pal.decor.sandstone));
                }
            }
        }
    }
}
