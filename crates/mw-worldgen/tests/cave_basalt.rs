//! `#2806` `lava_v2` 局域熔岩与 A6 玄武岩六棱柱廊验收测试。

use mw_world::{coord, ChunkPos, Coord, Registry};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_basalt::{tube_for_node, BasaltLavaPass, BasaltTube};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::generator::GenCtx;
use mw_worldgen::lava_v2::LavaV2Config;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn find_tube(_ctx: &GenCtx, cfg: LavaV2Config) -> (i64, BasaltTube) {
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        for rz in -10..=10 {
            for rx in -10..=10 {
                for node in region_nodes(seed, rx, rz) {
                    if let Some(t) = tube_for_node(seed, &node, cfg) {
                        let (cx, fy, cz) = t.center;
                        let (_, hw, h, _) = t.dims;
                        if hw >= 8
                            && g.ctx().height.surface(seed, cx, cz) >= fy + h + 6
                            && ZoneParams::sample(seed, cx, cz).heat >= cfg.heat_threshold
                        {
                            return (seed, t);
                        }
                    }
                }
            }
        }
    }
    panic!("expected A6 basalt tube");
}

fn chunk_range(lo: i64, hi: i64) -> std::ops::RangeInclusive<i32> {
    lo.div_euclid(SIZE) as i32..=hi.div_euclid(SIZE) as i32
}

#[test]
fn non_high_heat_y9_to_14_has_zero_lava_and_v1_stage_remains() {
    let gen = make_gen(42);
    assert!(gen.stages.iter().any(|s| s.name() == "lava"));
    let ctx = gen.ctx();
    let p = ctx.palette;
    let cfg = LavaV2Config::default();
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals))
        .with_slot(CavePassSlot::Deep5a, Box::new(BasaltLavaPass::new()))
        .build();
    let mut checked = 0usize;
    for cz in -6..=6 {
        for cx in -6..=6 {
            let mut slab = Slab::new(ChunkPos::new(cx, 0, cz), p.stone);
            let (ox, _, oz) = slab.origin();
            pipe.run_passes(&ctx, &mut slab);
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    if ZoneParams::sample(ctx.seed, x, z).heat < cfg.heat_threshold {
                        for y in 9..=14 {
                            assert_ne!(slab.get(x, y, z), Some(p.lava.source), "x={x} y={y} z={z}");
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 1000, "checked={checked}");
}

#[test]
fn a6_tube_has_varied_columns_recessed_trough_and_walkways() {
    let cfg = LavaV2Config::default();
    let base = make_gen(42);
    let (seed, t) = find_tube(&base.ctx(), cfg);
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = BasaltLavaPass::new();
    let blocks = CaveBlocksV2::default();
    let (cx0, fy, cz0) = t.center;
    let (len, hw, h, rec) = t.dims;
    let (ux, uz) = t.dir;
    let pad = len / 2 + hw + 2;
    let mut map: HashMap<ChunkPos, (Slab, CaveMask)> = HashMap::new();
    for cy in chunk_range(fy - rec - 3, fy + h + 2) {
        for cz in chunk_range(cz0 - pad, cz0 + pad) {
            for cx in chunk_range(cx0 - pad, cx0 + pad) {
                let pos = ChunkPos::new(coord(cx), coord(cy), coord(cz));
                let mut slab = Slab::new(pos, p.stone);
                let (ox, _, oz) = slab.origin();
                let mut mask = CaveMask::empty();
                let zone = ZoneParams::sample(seed, ox + 8, oz + 8);
                pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
                map.insert(pos, (slab, mask));
            }
        }
    }
    let get = |x: i64, y: i64, z: i64| {
        let pos = ChunkPos::new(
            x.div_euclid(SIZE) as Coord,
            y.div_euclid(SIZE) as Coord,
            z.div_euclid(SIZE) as Coord,
        );
        map.get(&pos).and_then(|(s, _)| s.get(x, y, z))
    };
    let mut heights = BTreeSet::new();
    let mut trough_found = false;
    let mut side_ok = [false, false];
    for dz in -pad..=pad {
        for dx in -pad..=pad {
            let (x, z) = (cx0 + dx, cz0 + dz);
            let (s, perp) = t.project(x, z);
            if s.abs() > len / 2 || perp.abs() > hw {
                continue;
            }
            let (in_col, col, row) = BasaltTube::hex_cell(x, z);
            if in_col && perp.abs() >= hw / 3 + 5 {
                let (fh, _) = t.column_heights(seed, col, row);
                heights.insert(fh);
            }
            if s == 0 && perp == 0 {
                let lava_y = fy - 1 - rec;
                assert_eq!(get(x, lava_y, z), Some(p.lava.source));
                assert_eq!(get(x, lava_y + 1, z), Some(p.air));
                assert_eq!(get(x, fy - 1, z), Some(p.air));
                trough_found = true;
            }
        }
    }
    for (idx, sign) in [-1_i64, 1_i64].iter().enumerate() {
        let mut clear = 0;
        for off in 1..=hw {
            let perp = sign * off;
            let (x, z) = (cx0 + (perp * (-uz)) / 1000, cz0 + (perp * ux) / 1000);
            if get(x, fy - 1, z) == Some(p.lava.basalt)
                && get(x, fy, z) == Some(p.air)
                && get(x, fy + 1, z) == Some(p.air)
            {
                clear += 1;
            }
        }
        side_ok[idx] = clear >= 3;
    }
    assert!(trough_found, "central lava trough missing");
    assert!(heights.len() >= 3, "heights={heights:?}");
    assert!(side_ok[0] && side_ok[1], "side_ok={side_ok:?}");
}

#[test]
fn basalt_pass_is_deterministic_across_orders_and_threads() {
    let gen = make_gen(42);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = Arc::new(BasaltLavaPass::new());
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
    let inter: Vec<_> = coords
        .iter()
        .step_by(2)
        .chain(coords.iter().skip(1).step_by(2))
        .copied()
        .collect();
    assert_eq!(fwd, run_seq(&inter));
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
fn basalt_trough_and_lining_preserve_locked_cells() {
    let cfg = LavaV2Config::default();
    let base = make_gen(42);
    let (seed, t) = find_tube(&base.ctx(), cfg);
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let (cx, fy, cz) = t.center;
    let cases = [
        (fy - 3, CaveMask::FLAG_FLOODED, p.water),
        (fy - 2, CaveMask::FLAG_LINED, p.stone),
        (fy - 1, CaveMask::FLAG_PROTECT, p.stone),
    ];
    let pass = BasaltLavaPass::new();
    let blocks = CaveBlocksV2::default();
    for (y, flag, block) in cases {
        let pos = ChunkPos::new(
            cx.div_euclid(SIZE) as Coord,
            y.div_euclid(SIZE) as Coord,
            cz.div_euclid(SIZE) as Coord,
        );
        let mut slab = Slab::new(pos, p.stone);
        let (ox, oy, oz) = slab.origin();
        let mut mask = CaveMask::empty();
        slab.set(cx, y, cz, block);
        mask.add_flags(
            (cx - ox) as usize,
            (y - oy) as usize,
            (cz - oz) as usize,
            flag,
        );
        let zone = ZoneParams::sample(seed, ox + 8, oz + 8);
        pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
        let got = slab.get(cx, y, cz);
        assert_eq!(got, Some(block), "y={y} flag={flag:#x}");
        assert_ne!(got, Some(p.lava.source));
    }
}
