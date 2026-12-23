//! 叶子 3a（冰斗、U 形谷、受控悬谷瀑布与地表钙华彩池）定量集成验收测试。

use mw_world::{BlockId, ChunkPos, Coord, Registry, AIR};
use mw_worldgen::access::{digest, ChunkAccess, Slab};
use mw_worldgen::generator::WorldGen;
use mw_worldgen::landforms::glacial as gl;
use mw_worldgen::palette::Palette;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::province::LayeredProvinces;
use mw_worldgen::surface_ctx::{ExclusionMask, NoExclusion, SurfaceCtx};
use std::collections::HashMap;

struct BlockAll;

impl ExclusionMask for BlockAll {
    fn excludes_surface(&self, _x: i64, _z: i64, _r: i64) -> bool {
        true
    }
}

fn world(seed: i64) -> (Palette, WorldGen, LayeredProvinces) {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let g = WorldGen::standard(seed, p.clone());
    (p, g, LayeredProvinces::default())
}

fn sample_region(
    ctx: &SurfaceCtx,
    x0: i64,
    x1: i64,
    y0: i64,
    y1: i64,
    z0: i64,
    z1: i64,
) -> HashMap<(i64, i64, i64), BlockId> {
    let mut map = HashMap::new();
    for cy in (y0 >> 4)..=(y1 >> 4) {
        for cz in (z0 >> 4)..=(z1 >> 4) {
            for cx in (x0 >> 4)..=(x1 >> 4) {
                let mut s = Slab::new(ChunkPos::new(cx as Coord, cy as Coord, cz as Coord), AIR);
                gl::apply(ctx, &mut s);
                let (ox, oy, oz) = s.origin();
                for z in oz.max(z0)..=(oz + 15).min(z1) {
                    for y in oy.max(y0)..=(oy + 15).min(y1) {
                        for x in ox.max(x0)..=(ox + 15).min(x1) {
                            if let Some(b) = s.get(x, y, z) {
                                map.insert((x, y, z), b);
                            }
                        }
                    }
                }
            }
        }
    }
    map
}

#[test]
fn glacial_profile_cirque_hanging_sealing_and_digest() {
    for gate in 11..=100 {
        let (hw, md) = gl::u_valley_params(gate);
        assert!(gl::quartic_drop(0, hw, md) - gl::quartic_drop(hw / 2, hw, md) <= 2);
        assert!(gl::quartic_drop(hw - 1, hw, md) >= 3);
    }

    let (p, gen, provs) = world(42);
    let gc = gen.ctx();
    let ctx = SurfaceCtx {
        gen: &gc,
        provinces: &provs,
        portals: &NoPortals,
        exclusions: &NoExclusion,
    };

    let c = (-20..=20)
        .find_map(|z| (-20..=20).find_map(|x| gl::cirque_in_cell(&ctx, x, z)))
        .expect("应找到冰斗");
    assert!((20..=36).contains(&c.radii.0) && (12..=28).contains(&c.levels.1));

    let hf = (-25..=25)
        .find_map(|z| (-25..=25).find_map(|x| gl::hanging_in_cell(&ctx, x, z)))
        .expect("应找到悬谷瀑布");
    let ((lx, ly, lz), (dx, dz), (drop, py), (pr, pd)) =
        (hf.lip, hf.cell_dir.1, hf.heights, hf.pool_rd);
    assert!((18..=40).contains(&drop) && (4..=6).contains(&pr) && (2..=3).contains(&pd));

    let lip_map = sample_region(&ctx, lx - 2, lx + 2, ly - 2, ly + 1, lz - 2, lz + 2);
    assert_eq!(lip_map.get(&(lx, ly, lz)), Some(&p.water));
    assert_eq!(lip_map.get(&(lx, ly - 1, lz)), Some(&p.stone));
    for (ox, oz) in [(-dx, -dz), (-dz, dx), (dz, -dx)] {
        assert_eq!(lip_map.get(&(lx + ox, ly, lz + oz)), Some(&p.stone));
    }

    let pad = pr + 4;
    let pool_map = sample_region(
        &ctx,
        lx - pad,
        lx + pad,
        py - pd - 1,
        py + 1,
        lz - pad,
        lz + pad,
    );
    let mut pool_water = 0usize;
    for (&(x, y, z), &b) in &pool_map {
        if b == p.water {
            pool_water += 1;
            let below = pool_map.get(&(x, y - 1, z)).copied();
            assert!(below == Some(p.water) || below == Some(p.stone));
            for (ox, oz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let nb = pool_map.get(&(x + ox, y, z + oz)).copied();
                assert!(nb == Some(p.water) || nb == Some(p.stone));
            }
        }
    }
    assert!(pool_water > 0, "承水潭应包含封闭水体格");

    let pos = ChunkPos::new((lx >> 4) as Coord, (ly >> 4) as Coord, (lz >> 4) as Coord);
    let (mut a, mut b) = (Slab::new(pos, AIR), Slab::new(pos, AIR));
    gl::apply(&ctx, &mut a);
    let _ = gl::cirque_in_cell(&ctx, 1, 2);
    gl::apply(&ctx, &mut b);
    assert_eq!(digest(&a.chunk), digest(&b.chunk));

    let blocked = SurfaceCtx {
        exclusions: &BlockAll,
        ..ctx
    };
    assert!(gl::cirque_in_cell(&blocked, c.cell_center.0 .0, c.cell_center.0 .1).is_none());
}
