//! 叶子 3b（火山口湖、玄武岩海崖/海蚀柱与冲积阶地/辫状河/牛轭湖平原）定量验收测试。

use mw_world::{ChunkPos, Coord, Registry, AIR};
use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::decor::Flora;
use mw_worldgen::envelope::column_envelope;
use mw_worldgen::generator::WorldGen;
use mw_worldgen::landforms::alluvial::{
    allows_alluvial, apply as apply_alluvial, apply_with_late, braid_a_layer, braid_b_layer,
    oxbow_in_cell, river_sample, terrace_height, CELL_OXBOW, SALT_ALLUVIAL_FAN, SALT_BRAID_A,
    SALT_BRAID_B, SALT_OXBOW_CELL, SALT_OXBOW_SHAPE,
};
use mw_worldgen::landforms::volcano_coast::{
    apply as apply_volcano, apply_volcano_envelope, gully_layer, seastack_in_cell,
    seastack_solid_at, volcano_in_cell, CELL_STACK, CELL_VOLCANO, MAX_VOLCANO_PEAK,
    PRIORITY_VOLCANIC_COAST, SALT_BASALT_HEX, SALT_SEASTACK_CELL, SALT_SEASTACK_PARAM,
    SALT_VOLCANO_GULLY, SALT_VOLCANO_PARAM, SALT_VOLCANO_SITE,
};
use mw_worldgen::late_terrain::LateBlocks;
use mw_worldgen::palette::Palette;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::province::{
    calm_weight, LandformProvince, LayeredProvinces, ProvinceSource, CALM_NEAR,
};
use mw_worldgen::surface_ctx::{ExclusionMask, NoExclusion, SurfaceCtx};
use mw_worldgen::terrain::SEA_LEVEL;
use std::thread;

struct BlockAll;
impl ExclusionMask for BlockAll {
    fn excludes_surface(&self, _x: i64, _z: i64, _r: i64) -> bool {
        true
    }
}

fn world(seed: i64) -> (Palette, WorldGen, LayeredProvinces) {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    (
        p.clone(),
        WorldGen::standard(seed, p),
        LayeredProvinces::default(),
    )
}

fn mk_ctx<'a>(g: &'a mw_worldgen::GenCtx<'a>, pr: &'a LayeredProvinces) -> SurfaceCtx<'a> {
    SurfaceCtx {
        gen: g,
        provinces: pr,
        portals: &NoPortals,
        exclusions: &NoExclusion,
    }
}

fn sample_block(ctx: &SurfaceCtx, x: i64, y: i64, z: i64, volcano: bool) -> mw_world::BlockId {
    let pos = ChunkPos::new(
        x.div_euclid(SIZE) as Coord,
        y.div_euclid(SIZE) as Coord,
        z.div_euclid(SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, AIR);
    if volcano {
        apply_volcano(ctx, &mut slab);
    } else {
        apply_alluvial(ctx, &mut slab);
    }
    slab.get(x, y, z).unwrap()
}

#[test]
fn salts_noise_version_and_priorities_match_spec() {
    assert_eq!(SALT_VOLCANO_SITE, 0xD50);
    assert_eq!(SALT_VOLCANO_PARAM, 0xD51);
    assert_eq!(SALT_VOLCANO_GULLY, 0xD52);
    assert_eq!(SALT_BASALT_HEX, 0xD54);
    assert_eq!(SALT_SEASTACK_CELL, 0xD56);
    assert_eq!(SALT_SEASTACK_PARAM, 0xD57);
    assert_eq!(SALT_ALLUVIAL_FAN, 0xD5A);
    assert_eq!(SALT_BRAID_A, 0xD5C);
    assert_eq!(SALT_BRAID_B, 0xD5D);
    assert_eq!(SALT_OXBOW_CELL, 0xD5E);
    assert_eq!(SALT_OXBOW_SHAPE, 0xD5F);
    assert_eq!(
        (
            gully_layer().version,
            braid_a_layer().version,
            braid_b_layer().version
        ),
        (2, 2, 2)
    );
    assert_eq!(CALM_NEAR, 200);
    assert!(PRIORITY_VOLCANIC_COAST > 50 && allows_alluvial(LandformProvince::AlluvialPlain));
    for p in [
        LandformProvince::VolcanicCoast,
        LandformProvince::Travertine,
        LandformProvince::KarstTowers,
        LandformProvince::MesaSlot,
    ] {
        assert!(!allows_alluvial(p));
    }
}

#[test]
fn calm_zone_and_exclusions_force_standard() {
    let (_, gen, provs) = world(42);
    let gc = gen.ctx();
    let ctx = mk_ctx(&gc, &provs);
    for pos in [ChunkPos::new(0, 4, 0), ChunkPos::new(-1, 4, -1)] {
        let mut s = Slab::new(pos, AIR);
        apply_volcano(&ctx, &mut s);
        apply_alluvial(&ctx, &mut s);
        assert_eq!(digest(&s.chunk), digest(&Slab::new(pos, AIR).chunk));
    }
    let blocked = SurfaceCtx {
        gen: &gc,
        provinces: &provs,
        portals: &NoPortals,
        exclusions: &BlockAll,
    };
    for cz in -8..=8 {
        for cx in -8..=8 {
            assert!(volcano_in_cell(&blocked, cx, cz).is_none());
            assert!(seastack_in_cell(&blocked, cx, cz).is_none());
            assert!(oxbow_in_cell(&blocked, cx, cz).is_none());
        }
    }
}

#[test]
fn volcano_crater_depth_sealed_bottom_peak_clamp_and_envelope() {
    let (p, gen, provs) = world(42);
    let gc = gen.ctx();
    let (ctx, cr) = (mk_ctx(&gc, &provs), &mk_ctx(&gc, &provs));
    let v = (-12..=12)
        .flat_map(|z| (-12..=12).filter_map(move |x| volcano_in_cell(cr, x, z)))
        .next()
        .expect("应找到破火山口");
    assert!(CELL_VOLCANO == 384 && calm_weight(v.center.0, v.center.1) > 0);
    assert!(v.rim_y <= MAX_VOLCANO_PEAK && v.rim_y - v.floor_y >= 20);
    let (cx, cz) = v.center;
    let mut env = column_envelope(&gc, cx, cz);
    apply_volcano_envelope(&ctx, cx, cz, &mut env);
    assert_eq!(env.carve_hint, Some(v.floor_y));
    for dz in -3..=3 {
        for dx in -3..=3 {
            for y in v.floor_y - 3..=v.floor_y {
                let b = sample_block(&ctx, cx + dx, y, cz + dz, true);
                assert!(b == p.lava.basalt || b == p.decor.deep_stone || b == p.lava.glass);
            }
        }
    }
    let pool = sample_block(&ctx, cx, v.floor_y + 1, cz, true);
    assert!(pool == p.water || pool == p.lava.source);
}

#[test]
fn seastack_surrounded_by_water_and_undercut_narrower_than_shaft() {
    let (p, gen, provs) = world(42);
    let gc = gen.ctx();
    let (ctx, cr) = (mk_ctx(&gc, &provs), &mk_ctx(&gc, &provs));
    let st = (-40..=40)
        .flat_map(|z| (-40..=40).filter_map(move |x| seastack_in_cell(cr, x, z)))
        .next()
        .expect("应找到海蚀柱");
    assert!(CELL_STACK == 96 && st.r_base < st.r_top && (1..=2).contains(&st.undercut));
    let (cx, cz) = st.center;
    let width_at = |y| {
        (-st.r_top - 2..=st.r_top + 2)
            .filter(|dx| seastack_solid_at(&st, 42, cx + dx, y, cz))
            .count()
    };
    assert!(width_at(SEA_LEVEL) < width_at(SEA_LEVEL + 6));
    let ring = st.r_top + 2;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        assert!(gc.height.surface(42, cx + dx * ring, cz + dz * ring) < SEA_LEVEL);
    }
    assert_eq!(
        sample_block(&ctx, cx + st.r_base + 1, SEA_LEVEL, cz, true),
        p.water
    );
}

#[test]
fn alluvial_terrace_has_flat_20_block_bench_and_detached_oxbow() {
    let (p, gen, provs) = world(42);
    let gc = gen.ctx();
    let ctx = mk_ctx(&gc, &provs);
    let mut best = 0_usize;
    for z in (-1600..=1600).step_by(32) {
        let (mut run, mut prev) = (0_usize, None::<i64>);
        for x in -1600..=1600 {
            let ty = (calm_weight(x, z) > 0
                && allows_alluvial(provs.sample(42, x, z).province)
                && river_sample(42, x, z).abs() >= 16)
                .then(|| terrace_height(river_sample(42, x, z).abs()))
                .flatten();
            match ty {
                Some(h) if prev.is_none_or(|ph| (ph - h).abs() <= 1) => {
                    run += 1;
                    prev = Some(h);
                    best = best.max(run);
                }
                _ => {
                    run = 0;
                    prev = None;
                }
            }
        }
    }
    assert!(best >= 20, "最长平坦阶地仅 {best} 格");
    let cr = &ctx;
    let lake = (-24..=24)
        .flat_map(|z| (-24..=24).filter_map(move |x| oxbow_in_cell(cr, x, z)))
        .next()
        .expect("应找到牛轭湖");
    assert!(CELL_OXBOW == 128 && (5..=8).contains(&lake.width));
    let mut water_cells = 0_usize;
    for dz in -lake.r_outer..=lake.r_outer {
        for dx in -lake.r_outer..=lake.r_outer {
            let (px, pz) = (lake.center.0 + dx, lake.center.1 + dz);
            if lake.contains_water(px, pz) {
                water_cells += 1;
                assert!(river_sample(42, px, pz).abs() >= 18);
            }
        }
    }
    assert!(water_cells >= 20);
    let late = LateBlocks {
        mud: p.dirt,
        hardpan: p.dirt,
        crag: p.stone,
        banded: p.stone,
        cattail: p.decor.flora(Flora::Cattail),
        kelp: p.decor.flora(Flora::Seagrass),
        leaf_pile: p.leaves,
        water_lily: p.decor.flora(Flora::GrassTuft),
        water_weed: p.decor.flora(Flora::Seagrass),
        stalagmite: p.stone,
        stalactite: p.stone,
        cave_moss: p.stone,
        glow_mushroom: p.stone,
        cave_crystal: p.stone,
        boulder: p.stone,
        spire: p.stone,
        arch: p.stone,
    };
    let pos = ChunkPos::new(
        lake.center.0.div_euclid(SIZE) as Coord,
        (SEA_LEVEL - 1).div_euclid(SIZE) as Coord,
        lake.center.1.div_euclid(SIZE) as Coord,
    );
    apply_with_late(&ctx, Some(&late), &mut Slab::new(pos, AIR));
}

#[test]
fn concurrent_and_out_of_order_digest_is_bit_exact() {
    let (p, gen, provs) = world(42);
    let positions = [
        ChunkPos::new(20, 4, -18),
        ChunkPos::new(-31, 4, 24),
        ChunkPos::new(45, 5, 30),
        ChunkPos::new(-16, 3, -42),
    ];
    let run = |g: &WorldGen, pr: &LayeredProvinces, pos: ChunkPos| {
        let gc = g.ctx();
        let ctx = mk_ctx(&gc, pr);
        let mut s = Slab::new(pos, AIR);
        apply_alluvial(&ctx, &mut s);
        apply_volcano(&ctx, &mut s);
        digest(&s.chunk)
    };
    let fwd: Vec<u64> = positions
        .iter()
        .map(|&pos| run(&gen, &provs, pos))
        .collect();
    let mut rev: Vec<u64> = positions
        .iter()
        .rev()
        .map(|&pos| run(&gen, &provs, pos))
        .collect();
    rev.reverse();
    let conc: Vec<u64> = positions
        .iter()
        .map(|&pos| {
            let pal = p.clone();
            thread::spawn(move || {
                run(
                    &WorldGen::standard(42, pal),
                    &LayeredProvinces::default(),
                    pos,
                )
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(fwd, rev);
    assert_eq!(fwd, conc);
}
