//! 生成器 v2 地表特殊地貌模块。
//!
//! 包含喀斯特峰林、3D 天生石桥与断崖岩厦等突破纯 2.5D 高度场的地貌实现。

pub mod alluvial;
pub mod bridge3d;
pub mod glacial;
pub mod karst;
pub mod mesa_slot;
pub mod shelter;
pub mod travertine_surface;
pub mod volcano_coast;
pub mod yardang;

use crate::access::SIZE;
use crate::palette::{BlockId, Palette};

/// 判断方块是否属于重力下落方块（禁止留在悬挑/桥底/岩厦顶盖外壳）。
pub(crate) fn is_falling(p: &Palette, b: BlockId) -> bool {
    b == p.sand || b == p.red_sand || b == p.gravel
}

/// 返回覆盖 `[origin - reach, origin + reach]` 区间（含区块跨度）的单元格坐标范围。
pub(crate) fn chunk_cell_range(origin: i64, cell: i64, reach: i64) -> (i64, i64) {
    (
        (origin - reach).div_euclid(cell),
        (origin + SIZE + reach).div_euclid(cell),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{digest, ChunkAccess, Slab};
    use crate::envelope::column_envelope;
    use crate::generator::WorldGen;
    use crate::landforms::bridge3d::{
        apply as apply_bridge, apply_bridge_envelope, bridge_in_cell, sample_axis,
    };
    use crate::landforms::karst::{
        apply as apply_karst, smoothstep_q10, surface_with_karst, tower_in_cell, tower_solid_at,
    };
    use crate::landforms::shelter::{apply as apply_shelter, shelter_in_cell, MIN_ROOF_THICKNESS};
    use crate::portals::NoPortals;
    use crate::province::{calm_weight, LayeredProvinces};
    use crate::surface_ctx::{ExclusionMask, NoExclusion, SurfaceCtx};
    use mw_world::Coord;
    use mw_world::{ChunkPos, Registry, AIR};

    struct BlockAll;
    impl ExclusionMask for BlockAll {
        fn excludes_surface(&self, _x: i64, _z: i64, _r: i64) -> bool {
            true
        }
    }

    fn test_world(seed: i64) -> (Palette, WorldGen, LayeredProvinces) {
        let mut reg = Registry::new();
        let palette = Palette::register(&mut reg).unwrap();
        let gen = WorldGen::standard(seed, palette.clone());
        (palette, gen, LayeredProvinces::default())
    }

    #[test]
    fn smoothstep_and_karst_exclusions() {
        assert_eq!(smoothstep_q10(0, 200, 1024), 0);
        assert_eq!(smoothstep_q10(200, 200, 1024), 0);
        assert_eq!(smoothstep_q10(612, 200, 1024), 512);
        assert_eq!(smoothstep_q10(1024, 200, 1024), 1024);
        assert_eq!(smoothstep_q10(499, 500, 500), 0);
        assert_eq!(smoothstep_q10(500, 500, 500), 1024);

        let (palette, gen, provs) = test_world(42);
        let gen_ctx = gen.ctx();
        let blocked = SurfaceCtx {
            gen: &gen_ctx,
            provinces: &provs,
            portals: &NoPortals,
            exclusions: &BlockAll,
        };
        assert!(tower_in_cell(&blocked, 10, 10).is_none());
        assert!(bridge_in_cell(&blocked, 2, 2).is_none());
        assert!(shelter_in_cell(&blocked, 5, 5).is_none());

        let ctx = SurfaceCtx {
            gen: &gen_ctx,
            provinces: &provs,
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        let mut found = None;
        for tcz in -40..=40 {
            for tcx in -40..=40 {
                if let Some(t) = tower_in_cell(&ctx, tcx, tcz) {
                    assert!(calm_weight(t.cx, t.cz) > 0);
                    assert!((25..=65).contains(&t.height) && (8..=16).contains(&t.r_base));
                    found = found.or(Some(t));
                }
            }
        }
        let t = found.expect("应找到喀斯特塔峰");
        let pos = ChunkPos::new(
            t.cx.div_euclid(16) as Coord,
            (t.base + 8).div_euclid(16) as Coord,
            t.cz.div_euclid(16) as Coord,
        );
        let mut slab = Slab::new(pos, AIR);
        apply_karst(&ctx, &mut slab);
        let (ox, oy, oz) = slab.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy..oy + SIZE {
                    if let Some(b) = slab.get(x, y, z) {
                        assert!(!is_falling(&palette, b));
                    }
                }
            }
        }
    }

    #[test]
    fn seed_42_bridges_meet_span_clearance_anchor_envelope_and_digest() {
        let (palette, gen, provs) = test_world(42);
        let gen_ctx = gen.ctx();
        let ctx = SurfaceCtx {
            gen: &gen_ctx,
            provinces: &provs,
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        let mut bridges = Vec::new();
        for bcz in -13..=12 {
            for bcx in -13..=12 {
                if let Some(br) = bridge_in_cell(&ctx, bcx, bcz) {
                    assert!((18..=44).contains(&br.span) && br.min_clearance >= 10);
                    bridges.push(br);
                }
            }
        }
        assert!(
            bridges.len() >= 3,
            "[-1600..1600] 仅找到 {} 座石桥",
            bridges.len()
        );
        let br = bridges[0];
        let ledge = karst::ledge_layer();
        for (end, other) in [(br.p0, br.p2), (br.p2, br.p0)] {
            let t = tower_in_cell(&ctx, end.0.div_euclid(32), end.2.div_euclid(32))
                .expect("桥端应对应塔峰");
            let (dx, dz) = (other.0 - t.cx, other.2 - t.cz);
            let len = (dx * dx + dz * dz).isqrt();
            let ln = ledge.sample(42, t.cx, t.cz);
            assert!((0..4).all(|k| {
                tower_solid_at(&t, t.cx + dx * k / len, end.1, t.cz + dz * k / len, ln)
            }));
        }
        let ((mx, my, mz), _) = sample_axis(&br, 16);
        let mut env = column_envelope(&gen_ctx, mx, mz);
        apply_bridge_envelope(&ctx, mx, mz, &mut env);
        let (e_lo, e_hi, _) = env.bridge_span.expect("桥中列应汇报 bridge_span");
        let (cx, cz) = (mx.div_euclid(16) as Coord, mz.div_euclid(16) as Coord);
        let cy0 = (my - 16).div_euclid(16) as Coord;
        let (mut a_lo, mut a_hi) = (i64::MAX, i64::MIN);
        for cy in cy0..=cy0 + 2 {
            let mut s = Slab::new(ChunkPos::new(cx, cy, cz), AIR);
            apply_bridge(&ctx, &mut s);
            for y in cy as i64 * 16..(cy as i64 + 1) * 16 {
                if let Some(b) = s.get(mx, y, mz).filter(|&b| b != AIR) {
                    assert!(!is_falling(&palette, b));
                    a_lo = a_lo.min(y);
                    a_hi = a_hi.max(y);
                }
            }
        }
        assert!(
            (a_lo - e_lo).abs() <= 1 && (a_hi - e_hi).abs() <= 1,
            "env=({e_lo},{e_hi}) act=({a_lo},{a_hi})"
        );
        let pos = ChunkPos::new(cx, cy0 + 1, cz);
        let (mut fwd, mut rev) = (Slab::new(pos, AIR), Slab::new(pos, AIR));
        apply_karst(&ctx, &mut fwd);
        apply_bridge(&ctx, &mut fwd);
        apply_shelter(&ctx, &mut fwd);
        let _ = bridge_in_cell(&ctx, br.cell.0 + 1, br.cell.1);
        apply_karst(&ctx, &mut rev);
        apply_bridge(&ctx, &mut rev);
        apply_shelter(&ctx, &mut rev);
        assert_eq!(digest(&fwd.chunk), digest(&rev.chunk));
    }

    #[test]
    fn shelter_preserves_roof_cap_and_hardens_falling_roof() {
        let (palette, gen, provs) = test_world(42);
        let gen_ctx = gen.ctx();
        let ctx = SurfaceCtx {
            gen: &gen_ctx,
            provinces: &provs,
            portals: &NoPortals,
            exclusions: &NoExclusion,
        };
        let mut found = None;
        for scz in -25..=25 {
            for scx in -25..=25 {
                if let Some(sh) = shelter_in_cell(&ctx, scx, scz) {
                    assert!(sh.slope >= 4 && calm_weight(sh.anchor.0, sh.anchor.2) > 0);
                    assert!(
                        (6..=12).contains(&sh.width)
                            && (5..=11).contains(&sh.height)
                            && (4..=8).contains(&sh.depth)
                    );
                    found = found.or(Some(sh));
                }
            }
        }
        let sh = found.expect("[-1600..1600] 应找到断崖岩厦");
        let tx = sh.anchor.0 + sh.dir_q8.0 * 3 / 256;
        let tz = sh.anchor.2 + sh.dir_q8.1 * 3 / 256;
        let col_top = surface_with_karst(&ctx, tx, tz);
        let mut carved_hi = None;
        for y in (sh.anchor.1 + 1)..=(col_top - MIN_ROOF_THICKNESS).min(sh.anchor.1 + sh.height) {
            if sh.in_ellipsoid(tx, y, tz) {
                carved_hi = Some(y);
            }
        }
        let ceil = carved_hi.expect("岩厦核心列应有可雕刻空间");
        assert!(col_top - ceil >= MIN_ROOF_THICKNESS);
        let pos = ChunkPos::new(
            tx.div_euclid(16) as Coord,
            (ceil + 1).div_euclid(16) as Coord,
            tz.div_euclid(16) as Coord,
        );
        let mut slab = Slab::new(pos, palette.stone);
        let _ = slab.set(tx, ceil + 1, tz, palette.sand);
        apply_shelter(&ctx, &mut slab);
        for y in (ceil + 1)..=(ceil + MIN_ROOF_THICKNESS).min(col_top) {
            if let Some(b) = slab.get(tx, y, tz) {
                assert_ne!(b, palette.air, "顶盖保护带被掏空");
                assert!(!is_falling(&palette, b), "顶盖保护带含重力方块");
            }
        }
    }
}
