//! 地表钙华彩池与热泉阶地（`version = 2`）。
//!
//! 在温热坡地（`SteamForest` / `Highland`）以整数扭曲 Voronoi（`F2 - F1 <= 2`）
//! 构造 4–7 级扇形阶梯与弧形池堤，水深 1–2 格；底面与池壁均以不透水实心岩封底，
//! 并向远景包络提供浅青水色覆盖。

use crate::access::{ChunkAccess, SIZE};
use crate::biome::Biome;
use crate::envelope::ColumnEnvelope;
use crate::hash::{below, hash2_versioned};
use crate::landforms::chunk_cell_range;
use crate::lattice::Layer;
use crate::province::{calm_weight, LandformProvince};
use crate::surface_ctx::SurfaceCtx;
use crate::terrain::SEA_LEVEL;
use crate::v2_dispatch::CaveBlocksV2;

const VER: u32 = 2;
/// 钙华彩池单元边长。
pub const CELL_TRAV: i64 = 128;
/// 钙华阶地最大水平半径。
pub const REACH_TRAV: i64 = 36;
/// 钙华池浅青水色覆盖档位。
pub const WATER_TONE_TRAVERTINE: u8 = 1;
/// 钙华站点盐值。
pub const SALT_TRAV_SITE: u32 = 0xD48;
/// 级数、落差与朝向盐值。
pub const SALT_TRAV_SHAPE: u32 = 0xD49;
/// 池堤坐标扭曲盐值（间距 10，幅 4）。
pub const SALT_TRAV_CELL_WARP: u32 = 0xD4A;
/// 弧形池堤 Voronoi 种子盐值。
pub const SALT_TRAV_VORONOI: u32 = 0xD4B;

const DIRS: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const TIER_LEN: i64 = 5;

/// 地表钙华彩池阶地描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TravertineSite {
    /// 单元 `(tcx, tcz)` 与中心 `(cx, cz)`。
    pub cell_center: ((i64, i64), (i64, i64)),
    /// 下坡 Q8 单位方向。
    pub dir_q8: (i64, i64),
    /// 级数（`4..=7`）与落差（`2..=4`）。
    pub step: (i64, i64),
    /// 半宽、顶池水面 Y 与坡降（`6..=20`）。
    pub geom: (i64, i64, i64),
}

impl TravertineSite {
    /// 返回第 `tier` 级水面高程。
    pub const fn water_y(&self, tier: i64) -> i64 {
        self.geom.1 - tier * self.step.1
    }
}

/// 构造 `version = 2` 池堤扭曲噪声层（间距 10，幅 4）。
pub const fn warp_layer() -> Layer {
    Layer::new_versioned(VER, SALT_TRAV_CELL_WARP, 10, 4)
}

/// 计算单元 `(tcx, tcz)` 内的钙华彩池站点。
pub fn site_in_cell(ctx: &SurfaceCtx, tcx: i64, tcz: i64) -> Option<TravertineSite> {
    let seed = ctx.gen.seed;
    let h0 = hash2_versioned(VER, seed, SALT_TRAV_SITE, tcx, tcz);
    if below(h0, 1000) >= 850 {
        return None;
    }
    let cx = tcx * CELL_TRAV + 36 + below(h0.rotate_left(17), 56) as i64;
    let cz = tcz * CELL_TRAV + 36 + below(h0.rotate_left(33), 56) as i64;
    let pv = ctx.provinces.sample(seed, cx, cz);
    let ok_b = matches!(
        ctx.gen.climate.biome(seed, cx, cz),
        Biome::SteamForest | Biome::Highland
    );
    if !ok_b || calm_weight(cx, cz) == 0 || ctx.exclusions.excludes_surface(cx, cz, REACH_TRAV - 4)
    {
        return None;
    }
    if pv.province != LandformProvince::Travertine || pv.weight_q10 < 256 {
        return None;
    }
    let h = |x, z| ctx.gen.height.surface(seed, x, z);
    let (gx, gz) = (
        h(cx + 16, cz) - h(cx - 16, cz),
        h(cx, cz + 16) - h(cx, cz - 16),
    );
    let drop = (gx * gx + gz * gz).isqrt();
    if !(6..=20).contains(&drop) {
        return None;
    }
    let hs = hash2_versioned(VER, seed, SALT_TRAV_SHAPE, tcx, tcz);
    let (tiers, td) = (
        4 + below(hs, 4) as i64,
        2 + below(hs.rotate_left(16), 3) as i64,
    );
    let top_y = h(cx, cz).clamp(SEA_LEVEL + tiers * td + 4, 210);
    let hw = 10 + below(hs.rotate_left(32), 6) as i64;
    Some(TravertineSite {
        cell_center: ((tcx, tcz), (cx, cz)),
        dir_q8: (-gx * 256 / drop, -gz * 256 / drop),
        step: (tiers, td),
        geom: (hw, top_y, drop),
    })
}

fn voronoi_edge(seed: i64, wx: i64, wz: i64) -> i64 {
    let (vx0, vz0, mut f1, mut f2) = (wx.div_euclid(16), wz.div_euclid(16), i64::MAX, i64::MAX);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let (vx, vz) = (vx0 + dx, vz0 + dz);
            let h = hash2_versioned(VER, seed, SALT_TRAV_VORONOI, vx, vz);
            let (sx, sz) = (
                vx * 16 + 2 + below(h, 12) as i64,
                vz * 16 + 2 + below(h.rotate_left(29), 12) as i64,
            );
            let d2 = (wx - sx) * (wx - sx) + (wz - sz) * (wz - sz);
            if d2 < f1 {
                (f2, f1) = (f1, d2);
            } else if d2 < f2 {
                f2 = d2;
            }
        }
    }
    f2.isqrt() - f1.isqrt()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Out,
    Rim(i64),
    Pool(i64, i64),
}

fn raw_cell(s: &TravertineSite, seed: i64, x: i64, z: i64, w: &Layer) -> Kind {
    let (cx, cz) = s.cell_center.1;
    let (dx, dz) = (x - cx, z - cz);
    let rel = (dx * s.dir_q8.0 + dz * s.dir_q8.1).div_euclid(256) + s.step.0 * TIER_LEN / 2;
    let across = (dx * (-s.dir_q8.1) + dz * s.dir_q8.0).div_euclid(256).abs();
    let t = rel / TIER_LEN;
    let tw = (s.geom.0 * (75 + t * 7) / 100).min(REACH_TRAV - 4);
    if !(0..s.step.0 * TIER_LEN).contains(&rel) || across > tw {
        return Kind::Out;
    }
    let (wx, wz) = (x + w.sample(seed, x, z), z + w.sample(seed, x + 53, z - 41));
    if rel == 0 || rel % TIER_LEN == TIER_LEN - 1 || across == tw || voronoi_edge(seed, wx, wz) <= 2
    {
        return Kind::Rim(t);
    }
    Kind::Pool(
        t,
        1 + (hash2_versioned(VER, seed, SALT_TRAV_SHAPE, cx + t, cz) & 1) as i64,
    )
}

pub(crate) fn cell_kind(s: &TravertineSite, seed: i64, x: i64, z: i64, w: &Layer) -> Kind {
    match raw_cell(s, seed, x, z, w) {
        Kind::Pool(t, d) => {
            let rim = DIRS.iter().any(|&(ox, oz)| {
                let n = raw_cell(s, seed, x + ox, z + oz, w);
                matches!(n, Kind::Out) || matches!(n, Kind::Pool(nt, _) if nt != t)
            });
            if rim {
                Kind::Rim(t)
            } else {
                Kind::Pool(t, d)
            }
        }
        other => other,
    }
}

/// 若 `(x, z)` 位于钙华彩池水面列，设置 `env.water_tone_override` 为浅青档位。
pub fn apply_travertine_envelope(ctx: &SurfaceCtx, x: i64, z: i64, env: &mut ColumnEnvelope) {
    let w = warp_layer();
    for tz in (z - REACH_TRAV).div_euclid(CELL_TRAV)..=(z + REACH_TRAV).div_euclid(CELL_TRAV) {
        for tx in (x - REACH_TRAV).div_euclid(CELL_TRAV)..=(x + REACH_TRAV).div_euclid(CELL_TRAV) {
            if site_in_cell(ctx, tx, tz)
                .is_some_and(|s| matches!(cell_kind(&s, ctx.gen.seed, x, z, &w), Kind::Pool(..)))
            {
                env.water_tone_override = Some(WATER_TONE_TRAVERTINE);
                return;
            }
        }
    }
}

/// 使用可选 `6a` 方块槽位（默认回退至 `decor.limestone`）将钙华阶地写入 `chunk`。
pub fn apply_with_blocks(ctx: &SurfaceCtx, blocks: &CaveBlocksV2, chunk: &mut dyn ChunkAccess) {
    let ((ox, oy, oz), p, seed, w) = (chunk.origin(), ctx.gen.palette, ctx.gen.seed, warp_layer());
    let rim = blocks.travertine_or(p);
    let (x0, x1) = chunk_cell_range(ox, CELL_TRAV, REACH_TRAV);
    let (z0, z1) = chunk_cell_range(oz, CELL_TRAV, REACH_TRAV);
    for tz in z0..=z1 {
        for tx in x0..=x1 {
            let Some(s) = site_in_cell(ctx, tx, tz) else {
                continue;
            };
            let (sx, sz) = s.cell_center.1;
            for z in oz.max(sz - REACH_TRAV)..=(oz + SIZE - 1).min(sz + REACH_TRAV) {
                for x in ox.max(sx - REACH_TRAV)..=(ox + SIZE - 1).min(sx + REACH_TRAV) {
                    let (lo, hi, bed, wt) = match cell_kind(&s, seed, x, z, &w) {
                        Kind::Out => continue,
                        Kind::Pool(t, d) => (
                            s.water_y(t) - d - 1,
                            s.water_y(t),
                            s.water_y(t) - d,
                            p.water,
                        ),
                        Kind::Rim(t) => {
                            let (mut h, mut l) = (s.water_y(t), s.water_y(t) - 3);
                            for &(dx, dz) in &DIRS {
                                if let Kind::Pool(nt, nd) = raw_cell(&s, seed, x + dx, z + dz, &w) {
                                    (h, l) = (h.max(s.water_y(nt)), l.min(s.water_y(nt) - nd - 1));
                                }
                            }
                            (ctx.gen.height.surface(seed, x, z).min(l), h, h, rim)
                        }
                    };
                    for y in oy.max(lo)..=(oy + SIZE - 1).min(hi + 5) {
                        chunk.set(
                            x,
                            y,
                            z,
                            [rim, wt, p.air][(y > bed) as usize + (y > hi) as usize],
                        );
                    }
                }
            }
        }
    }
}

/// 使用默认回退方块将覆盖当前区块的钙华彩池写入 `chunk`。
pub fn apply(ctx: &SurfaceCtx, chunk: &mut dyn ChunkAccess) {
    apply_with_blocks(ctx, &CaveBlocksV2::default(), chunk);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{digest, Slab};

    #[test]
    fn travertine_tiers_sealing_and_digest() {
        let mut r = mw_world::Registry::new();
        let p = crate::palette::Palette::register(&mut r).unwrap();
        let g = crate::generator::WorldGen::standard(42, p.clone());
        let (gc, w, pr) = (
            g.ctx(),
            warp_layer(),
            crate::province::LayeredProvinces::default(),
        );
        let cx = SurfaceCtx {
            gen: &gc,
            provinces: &pr,
            portals: &crate::portals::NoPortals,
            exclusions: &crate::surface_ctx::NoExclusion,
        };
        let s = (-25..=25)
            .find_map(|z| (-25..=25).find_map(|x| site_in_cell(&cx, x, z)))
            .unwrap();
        let (mut m, mut ok, (sx, sz)) = (0u8, false, s.cell_center.1);
        for z in sz - REACH_TRAV..=sz + REACH_TRAV {
            for x in sx - REACH_TRAV..=sx + REACH_TRAV {
                let Kind::Pool(t, d) = cell_kind(&s, 42, x, z, &w) else {
                    continue;
                };
                assert!((1..=2).contains(&d));
                m |= 1u8 << t;
                if !ok {
                    let y = s.water_y(t) - d;
                    let q =
                        mw_world::ChunkPos::new((x >> 4) as i32, (y >> 4) as i32, (z >> 4) as i32);
                    let (mut a, mut b) = (Slab::new(q, mw_world::AIR), Slab::new(q, mw_world::AIR));
                    apply(&cx, &mut a);
                    let _ = voronoi_edge(42, x, z);
                    apply(&cx, &mut b);
                    assert_eq!(
                        (a.get(x, y, z), digest(&a.chunk)),
                        (Some(p.decor.limestone), digest(&b.chunk))
                    );
                    let mut e = crate::envelope::column_envelope(&gc, x, z);
                    apply_travertine_envelope(&cx, x, z, &mut e);
                    assert_eq!(e.water_tone_override, Some(WATER_TONE_TRAVERTINE));
                    ok = true;
                }
                for &(ox, oz) in &DIRS {
                    let nk = cell_kind(&s, 42, x + ox, z + oz, &w);
                    assert!(
                        matches!(nk, Kind::Rim(_)) || matches!(nk, Kind::Pool(nt, _) if nt == t)
                    );
                }
            }
        }
        assert!(ok && (4..=7).contains(&s.step.0) && (0..=3).any(|k| (m >> k) & 0xF == 0xF));
    }
}
