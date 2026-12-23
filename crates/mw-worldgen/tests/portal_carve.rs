//! `#2802` 门控入口雕刻与远景包络联动验收测试。

use mw_world::{coord, ChunkPos, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::envelope::ColumnEnvelope;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::palette::Palette;
use mw_worldgen::portal_carve::{
    apply_portal_envelope, column_envelope_with_portals, portals_in_unexcluded, MaskedPortals,
    PortalCarveStage,
};
use mw_worldgen::portals::{DefaultPortals, PortalKind, PortalSource, PortalSpec};
use mw_worldgen::province::{calm_weight, LandformProvince as Prov, StandardProvinces};
use mw_worldgen::surface_ctx::{ExclusionMask, NoExclusion, StageV2, SurfaceCtx};
use mw_worldgen::terrain::SEA_LEVEL;
use mw_worldgen::GenCtx;

struct BoxEx(i64, i64, i64, i64);
impl ExclusionMask for BoxEx {
    fn excludes_surface(&self, x: i64, z: i64, r: i64) -> bool {
        x + r >= self.0 && x - r <= self.2 && z + r >= self.1 && z - r <= self.3
    }
}

struct Fixed(Vec<PortalSpec>);
impl PortalSource for Fixed {
    fn portals_in(&self, _: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec> {
        let ok = |s: &&PortalSpec| {
            let r = i64::from(s.radius);
            s.anchor.0 + r >= x0
                && s.anchor.0 - r <= x1
                && s.anchor.2 + r >= z0
                && s.anchor.2 - r <= z1
        };
        self.0.iter().filter(ok).copied().collect()
    }
    fn roof_unlock_y(&self, _: &GenCtx, x: i64, z: i64) -> Option<i64> {
        let in_r = |s: &&PortalSpec| {
            (x - s.anchor.0).pow(2) + (z - s.anchor.2).pow(2) <= i64::from(s.radius).pow(2)
        };
        self.0.iter().filter(in_r).map(|s| s.throat_bottom).min()
    }
}

fn setup(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}
fn cpos(x: i64, y: i64, z: i64) -> ChunkPos {
    let c = |v: i64| v.div_euclid(SIZE) as i32;
    ChunkPos::new(coord(c(x)), coord(c(y)), coord(c(z)))
}
fn sctx<'a>(
    gen: &'a GenCtx<'a>,
    portals: &'a dyn PortalSource,
    exclusions: &'a dyn ExclusionMask,
) -> SurfaceCtx<'a> {
    SurfaceCtx {
        gen,
        provinces: &StandardProvinces,
        portals,
        exclusions,
    }
}
fn spec(
    kind: PortalKind,
    anchor: (i64, i64, i64),
    radius: i32,
    throat_bottom: i64,
    drops_far_height: bool,
    province: Prov,
) -> PortalSpec {
    PortalSpec {
        kind,
        anchor,
        dir_q8: (256, 0),
        radius,
        throat_top: anchor.1,
        throat_bottom,
        has_water: kind == PortalKind::SeaCave,
        drops_far_height,
        province,
    }
}

#[test]
fn all_six_portal_kinds_exist_across_seeds() {
    for seed in [7, 42, -99] {
        let wg = setup(seed);
        let all = DefaultPortals.portals_in(&wg.ctx(), -2000, -2000, 2000, 2000);
        assert!(all.iter().all(|p| calm_weight(p.anchor.0, p.anchor.2) > 0));
        for kind in PortalKind::ALL {
            assert!(
                all.iter().any(|p| p.kind == kind),
                "seed={seed} missing {kind:?}"
            );
        }
    }
}

#[test]
fn exclusion_mask_blocks_portals_and_carving() {
    let wg = setup(7);
    let gen = wg.ctx();
    let (ax, ay, az) = DefaultPortals.portals_in(&gen, -600, -600, 600, 600)[0].anchor;
    let ex = BoxEx(ax - 40, az - 40, ax + 40, az + 40);
    let (x0, z0, x1, z1) = (ax - 8, az - 8, ax + 8, az + 8);
    assert!(MaskedPortals::new(&DefaultPortals, &ex)
        .portals_in(&gen, x0, z0, x1, z1)
        .is_empty());
    let ctx = sctx(&gen, &DefaultPortals, &ex);
    assert!(portals_in_unexcluded(&ctx, x0, z0, x1, z1).is_empty());
    let pos = cpos(ax, ay, az);
    let base = wg.chunk(pos);
    let mut slab = Slab {
        pos,
        chunk: base.clone(),
    };
    PortalCarveStage.apply_v2(&ctx, &mut slab);
    assert_eq!(digest(&base), digest(&slab.chunk));
}

#[test]
fn non_portal_columns_keep_four_block_roof_and_calm_zone_is_noop() {
    let wg = setup(42);
    let gen = wg.ctx();
    let ctx = sctx(&gen, &DefaultPortals, &NoExclusion);
    let cp = ChunkPos::new(0, 4, 0);
    let cb = wg.chunk(cp);
    let mut cs = Slab {
        pos: cp,
        chunk: cb.clone(),
    };
    PortalCarveStage.apply_v2(&ctx, &mut cs);
    assert_eq!(digest(&cb), digest(&cs.chunk));

    let sink = DefaultPortals
        .portals_in(&gen, -600, -600, 600, 600)
        .into_iter()
        .find(|p| p.kind == PortalKind::Sinkhole)
        .expect("sinkhole");
    let mut slab = Slab::new(
        cpos(sink.anchor.0, sink.anchor.1 - 2, sink.anchor.2),
        gen.palette.stone,
    );
    PortalCarveStage.apply_v2(&ctx, &mut slab);
    let (ox, oy, oz) = slab.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            if DefaultPortals.roof_unlock_y(&gen, x, z).is_none() {
                let s = gen.height.surface(gen.seed, x, z);
                for y in (s - 3).max(oy)..=s.min(oy + SIZE - 1) {
                    assert_eq!(slab.get(x, y, z), Some(gen.palette.stone));
                }
            }
        }
    }
}

#[test]
fn envelope_hints_and_rim_hardening_and_order_determinism() {
    let wg = setup(7);
    let gen = wg.ctx();
    let ss = gen.height.surface(gen.seed, 300, 300);
    let cs = gen.height.surface(gen.seed, 420, 300);
    let xs = gen.height.surface(gen.seed, 540, 300).max(SEA_LEVEL + 12);
    let src = Fixed(vec![
        spec(
            PortalKind::Sinkhole,
            (300, ss, 300),
            10,
            32,
            true,
            Prov::KarstTowers,
        ),
        spec(
            PortalKind::CliffMouth,
            (420, cs, 300),
            5,
            (cs - 10).max(20),
            false,
            Prov::MesaSlot,
        ),
        spec(
            PortalKind::SeaCave,
            (540, xs, 300),
            5,
            SEA_LEVEL - 6,
            false,
            Prov::VolcanicCoast,
        ),
    ]);
    let ctx = sctx(&gen, &src, &NoExclusion);
    assert_eq!(
        column_envelope_with_portals(&ctx, 300, 300).carve_hint,
        Some(40)
    );
    assert_eq!(
        column_envelope_with_portals(&ctx, 420, 300).carve_hint,
        None
    );
    let mut env = ColumnEnvelope {
        base_top: (xs, gen.palette.stone),
        bridge_span: None,
        carve_hint: None,
        water_tone_override: None,
    };
    apply_portal_envelope(&ctx, 540, 300, &mut env);
    assert!(env.carve_hint.is_none() && env.bridge_span.is_some());

    let mut slab = Slab::new(cpos(312, ss - 2, 300), gen.palette.sand);
    PortalCarveStage.apply_v2(&ctx, &mut slab);
    let (ox, oy, oz) = slab.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            if (x - 300).pow(2) + (z - 300).pow(2) <= 169 {
                let s = gen.height.surface(gen.seed, x, z);
                for y in oy.max(32)..=s.min(oy + SIZE - 1) {
                    assert_ne!(slab.get(x, y, z).unwrap(), gen.palette.sand);
                }
            }
        }
    }
    let ps = [
        ChunkPos::new(18, 4, 18),
        ChunkPos::new(19, 4, 18),
        ChunkPos::new(26, 4, 18),
    ];
    let run = |o: &[ChunkPos]| {
        o.iter()
            .map(|&p| {
                let mut s = Slab::new(p, gen.palette.stone);
                PortalCarveStage.apply_v2(&ctx, &mut s);
                digest(&s.chunk)
            })
            .collect::<Vec<_>>()
    };
    let mut rev = ps;
    rev.reverse();
    let mut bwd = run(&rev);
    bwd.reverse();
    assert_eq!(run(&ps), bwd);
}

#[test]
fn thermal_fissure_and_cliff_mouth_span_chunks_and_open_ends_to_surface() {
    let wg = setup(7);
    let gen = wg.ctx();
    let (ax, az, cz) = (319, 300, 400);
    let sa = gen.height.surface(gen.seed, ax, az);
    let sc = gen.height.surface(gen.seed, ax, cz);
    let src = Fixed(vec![
        spec(
            PortalKind::ThermalFissure,
            (ax, sa, az),
            4,
            18,
            false,
            Prov::Travertine,
        ),
        spec(
            PortalKind::CliffMouth,
            (ax, sc, cz),
            4,
            (sc - 10).max(20),
            false,
            Prov::MesaSlot,
        ),
    ]);
    let ctx = sctx(&gen, &src, &NoExclusion);
    assert!(portals_in_unexcluded(&ctx, 328, 296, 335, 303)
        .iter()
        .any(|p| p.kind == PortalKind::ThermalFissure));
    assert!(portals_in_unexcluded(&ctx, 328, 396, 335, 403)
        .iter()
        .any(|p| p.kind == PortalKind::CliffMouth));

    let (ex, ez) = (ax + 7, az + 1);
    let es = gen.height.surface(gen.seed, ex, ez);
    assert!(src.roof_unlock_y(&gen, ex, ez).is_none());
    let mut slab = Slab::new(cpos(ex, es, ez), gen.palette.stone);
    PortalCarveStage.apply_v2(&ctx, &mut slab);
    assert_eq!(slab.get(ex, es, ez), Some(gen.palette.air));
}
