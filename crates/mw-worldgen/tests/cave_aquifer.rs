//! `#2807` A7 承压暗河虹吸、气穴室与 `FLAG_LINED` 防水封壳验收测试。

use mw_world::{coord, ChunkPos, Coord, Registry};
use std::collections::HashMap;

use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_aquifer::{aquifer_for_node, AquiferPass, AquiferSpec, Fill};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::generator::GenCtx;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn find_aquifer() -> (i64, AquiferSpec) {
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        let ctx = g.ctx();
        for rz in -10..=10 {
            for rx in -10..=10 {
                for node in region_nodes(seed, rx, rz) {
                    if let Some(sp) = aquifer_for_node(seed, &node) {
                        let lc = sp.loop_cfg;
                        let max_b = sp.bell_r[0].max(sp.bell_r[1]);
                        if ctx.height.surface(seed, lc.x0, lc.z0) >= lc.h_head + max_b + 8 {
                            return (seed, sp);
                        }
                    }
                }
            }
        }
    }
    panic!("expected A7 aquifer");
}

fn chunk_range(lo: i64, hi: i64) -> std::ops::RangeInclusive<i32> {
    lo.div_euclid(SIZE) as i32..=hi.div_euclid(SIZE) as i32
}

fn render_spec(ctx: &GenCtx, sp: &AquiferSpec) -> HashMap<ChunkPos, (Slab, CaveMask)> {
    let p = ctx.palette;
    let lc = sp.loop_cfg;
    let max_b = sp.bell_r[0].max(sp.bell_r[1]);
    let pad = lc.len / 2 + max_b + 8;
    let pass = AquiferPass::new();
    let blocks = CaveBlocksV2::default();
    let mut map = HashMap::new();
    for cy in chunk_range(lc.h_head - max_b - 4, lc.h_head + max_b + 4) {
        for cz in chunk_range(lc.z0 - pad, lc.z0 + pad) {
            for cx in chunk_range(lc.x0 - pad, lc.x0 + pad) {
                let pos = ChunkPos::new(coord(cx), coord(cy), coord(cz));
                let mut slab = Slab::new(pos, p.stone);
                let (ox, _, oz) = slab.origin();
                let mut mask = CaveMask::empty();
                let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
                pass.apply_pass(ctx, zone, &blocks, &mut mask, &mut slab);
                map.insert(pos, (slab, mask));
            }
        }
    }
    map
}

#[test]
fn aquifer_head_siphon_bells_and_zero_leaks() {
    let (seed, sp) = find_aquifer();
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let lc = sp.loop_cfg;
    assert!((16..=26).contains(&lc.h_head));
    assert!(lc.siphon_len <= 14);
    let map = render_spec(&ctx, &sp);
    let sample = |x: i64, y: i64, z: i64| {
        let pos = ChunkPos::new(
            x.div_euclid(SIZE) as Coord,
            y.div_euclid(SIZE) as Coord,
            z.div_euclid(SIZE) as Coord,
        );
        map.get(&pos).map(|(s, m)| {
            let (ox, oy, oz) = s.origin();
            (
                s.get(x, y, z).unwrap(),
                m.flags((x - ox) as usize, (y - oy) as usize, (z - oz) as usize),
            )
        })
    };
    const N6: [(i64, i64, i64); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    let mut water_count = 0usize;
    let mut leaks = 0usize;
    for (pos, (slab, _)) in &map {
        let (ox, oy, oz) = slab.origin();
        let _ = pos;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy..oy + SIZE {
                    if sp.fill_at(&ctx, (x, y, z)) != Some(Fill::Water) {
                        continue;
                    }
                    assert!(y <= lc.h_head, "water above head: y={y} > {}", lc.h_head);
                    water_count += 1;
                    for (dx, dy, dz) in N6 {
                        let n = (x + dx, y + dy, z + dz);
                        if sp.fill_at(&ctx, n) == Some(Fill::Water) {
                            continue;
                        }
                        if dy == 1 && sp.fill_at(&ctx, n) == Some(Fill::Air) {
                            continue;
                        }
                        let Some((nb, nf)) = sample(n.0, n.1, n.2) else {
                            continue;
                        };
                        let sealed = nb != p.air
                            && nb != p.water
                            && nb != p.lava.source
                            && nf & CaveMask::FLAG_LINED != 0;
                        if !sealed {
                            leaks += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(water_count > 100, "water_count={water_count}");
    assert_eq!(leaks, 0, "found {leaks} water leaks");

    // 闭顶虹吸段连续长度 <= 14
    let (mut cur, mut max_closed) = (0_i64, 0_i64);
    for s in -lc.len / 2..=lc.len / 2 {
        let wp = sp.wander(seed, s);
        let x = lc.x0 + (s * lc.ux + wp * -lc.uz) / 1000;
        let z = lc.z0 + (s * lc.uz + wp * lc.ux) / 1000;
        let has_air = ((lc.h_head + 1)..=(lc.h_head + 16))
            .any(|y| sp.fill_at(&ctx, (x, y, z)) == Some(Fill::Air));
        if !has_air {
            cur += 1;
            max_closed = max_closed.max(cur);
        } else {
            cur = 0;
        }
    }
    assert!(max_closed <= 14, "max_closed={max_closed}");

    // 至少 2 处净高 >= 6 的干顶气穴室
    let mut bells_ok = 0;
    for &bc in &lc.bell_centers {
        let wp = sp.wander(seed, bc);
        let x = lc.x0 + (bc * lc.ux + wp * -lc.uz) / 1000;
        let z = lc.z0 + (bc * lc.uz + wp * lc.ux) / 1000;
        let air_h = ((lc.h_head + 1)..=(lc.h_head + 16))
            .filter(|&y| sp.fill_at(&ctx, (x, y, z)) == Some(Fill::Air))
            .count();
        if air_h >= 6 {
            bells_ok += 1;
        }
    }
    assert!(bells_ok >= 2, "bells_ok={bells_ok}");
}

#[test]
fn aquifer_pass_is_deterministic_across_orders_and_threads() {
    let gen = make_gen(42);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = AquiferPass::new();
    let blocks = CaveBlocksV2::default();
    let coords: Vec<ChunkPos> = (0..2)
        .flat_map(|cy| (0..3).flat_map(move |cz| (0..3).map(move |cx| ChunkPos::new(cx, cy, cz))))
        .collect();
    let run_one = |pos: ChunkPos| {
        let mut slab = Slab::new(pos, p.stone);
        let (ox, _, oz) = slab.origin();
        let mut mask = CaveMask::empty();
        let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
        pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
        (pos, digest(&slab.chunk))
    };
    let run_seq = |order: &[ChunkPos]| {
        let mut out: Vec<_> = order.iter().copied().map(run_one).collect();
        out.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
        out
    };
    let fwd = run_seq(&coords);
    let mut rev = coords.clone();
    rev.reverse();
    assert_eq!(fwd, run_seq(&rev));
    let mut par: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = coords
            .iter()
            .copied()
            .map(|pos| s.spawn(move || run_one(pos)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    par.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
    assert_eq!(fwd, par);
}

#[test]
fn aquifer_respects_higher_priority_and_seals_precarved_neighbors() {
    let (seed, sp) = find_aquifer();
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let lc = sp.loop_cfg;
    let wp = sp.wander(seed, 0);
    let cx = lc.x0 + (wp * -lc.uz) / 1000;
    let cz = lc.z0 + (wp * lc.ux) / 1000;
    let wy = lc.h_head - sp.radius - 1;
    let pos = ChunkPos::new(
        cx.div_euclid(SIZE) as Coord,
        wy.div_euclid(SIZE) as Coord,
        cz.div_euclid(SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, p.air);
    let (ox, oy, oz) = slab.origin();
    let mut mask = CaveMask::empty();
    slab.set(cx, wy, cz, p.air);
    mask.set_kind(
        (cx - ox) as usize,
        (wy - oy) as usize,
        (cz - oz) as usize,
        mw_worldgen::cave_mask::CaveKind::A1Sinkhole,
    );
    AquiferPass::new().apply_pass(
        &ctx,
        ZoneParams::sample(seed, ox + 8, oz + 8),
        &CaveBlocksV2::default(),
        &mut mask,
        &mut slab,
    );
    assert_eq!(slab.get(cx, wy, cz), Some(p.air));
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            for y in oy..oy + SIZE {
                if slab.get(x, y, z) == Some(p.water) {
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if let Some(nb) = slab.get(x + dx, y, z + dz) {
                            if (x + dx, y, z + dz) != (cx, wy, cz) {
                                assert_ne!(nb, p.air, "precarved neighbor leaked");
                            }
                        }
                    }
                }
            }
        }
    }
}
