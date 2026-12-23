//! `#2808` A8 晶洞/盐丘与 A9 地热烟囱热泉廊道定量验收测试。

use mw_world::{coord, ChunkPos, Coord, Registry};
use std::collections::{BTreeSet, HashMap};

use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_geode::{geode_for_node, GeodeChamber, GeodeKind};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::cave_thermal::{thermal_for_node, DeepChamberPass, ThermalCorridor};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::decor::Flora;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn chunk_range(lo: i64, hi: i64) -> std::ops::RangeInclusive<i32> {
    lo.div_euclid(SIZE) as i32..=hi.div_euclid(SIZE) as i32
}

fn render_box(
    seed: i64,
    lo: (i64, i64, i64),
    hi: (i64, i64, i64),
    bl: CaveBlocksV2,
) -> (WorldGen, HashMap<ChunkPos, (Slab, CaveMask)>) {
    let gen = make_gen(seed);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = DeepChamberPass::new();
    let mut map = HashMap::new();
    for cy in chunk_range(lo.1, hi.1) {
        for cz in chunk_range(lo.2, hi.2) {
            for cx in chunk_range(lo.0, hi.0) {
                let pos = ChunkPos::new(coord(cx), coord(cy), coord(cz));
                let mut slab = Slab::new(pos, p.stone);
                let (ox, _, oz) = slab.origin();
                let mut mask = CaveMask::empty();
                pass.apply_pass(
                    &ctx,
                    ZoneParams::sample(seed, ox + 8, oz + 8),
                    &bl,
                    &mut mask,
                    &mut slab,
                );
                map.insert(pos, (slab, mask));
            }
        }
    }
    (gen, map)
}

fn get_block(
    map: &HashMap<ChunkPos, (Slab, CaveMask)>,
    (x, y, z): (i64, i64, i64),
) -> Option<mw_world::BlockId> {
    let pos = ChunkPos::new(
        x.div_euclid(SIZE) as Coord,
        y.div_euclid(SIZE) as Coord,
        z.div_euclid(SIZE) as Coord,
    );
    map.get(&pos).and_then(|(s, _)| s.get(x, y, z))
}

fn find_geode(want_salt: bool) -> (i64, GeodeChamber) {
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        for rz in -10..=10 {
            for rx in -10..=10 {
                for node in region_nodes(seed, rx, rz) {
                    if let Some(ch) = geode_for_node(seed, &node) {
                        let is_salt = matches!(ch.kind, GeodeKind::SaltDome { .. });
                        let (cx, cy, cz) = ch.center;
                        if is_salt == want_salt && g.ctx().height.surface(seed, cx, cz) >= cy + 28 {
                            return (seed, ch);
                        }
                    }
                }
            }
        }
    }
    panic!("expected A8 want_salt={want_salt}");
}

fn find_thermal() -> (i64, ThermalCorridor) {
    for seed in [42, 2026, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let g = make_gen(seed);
        for rz in -10..=10 {
            for rx in -10..=10 {
                for node in region_nodes(seed, rx, rz) {
                    if let Some(tc) = thermal_for_node(seed, &node) {
                        let (cx, fy, cz) = tc.center;
                        if g.ctx().height.surface(seed, cx, cz) >= fy + tc.dims.2 + 8 {
                            return (seed, tc);
                        }
                    }
                }
            }
        }
    }
    panic!("expected A9 thermal corridor");
}

#[test]
fn a8_geode_has_closed_rind_and_clear_center() {
    let (seed, ch) = find_geode(false);
    let GeodeKind::Geode { inner: (r, ry), .. } = ch.kind else {
        unreachable!()
    };
    let (cx, cy, cz) = ch.center;
    let lo = (cx - r - 3, cy - ry - 3, cz - r - 3);
    let hi = (cx + r + 3, cy + ry + 3, cz + r + 3);
    let (gen, map) = render_box(seed, lo, hi, CaveBlocksV2::default());
    let p = gen.ctx().palette;
    let crys = p.decor.flora(Flora::GlowFern);
    let mut shell_n = 0usize;
    let mut open_n = 0usize;
    for z in lo.2..=hi.2 {
        for x in lo.0..=hi.0 {
            for y in lo.1..=hi.1 {
                let (dx, dy, dz) = (x - cx, y - cy, z - cz);
                let b = get_block(&map, (x, y, z));
                if dx * dx + dy * dy + dz * dz < 16 {
                    assert_ne!(b, Some(crys), "crystal entered center r < 4");
                }
                let in_i = (dx * dx + dz * dz) * ry * ry + dy * dy * r * r <= r * r * ry * ry;
                let (ro, ryo) = (r + 2, ry + 2);
                let in_o =
                    (dx * dx + dz * dz) * ryo * ryo + dy * dy * ro * ro <= ro * ro * ryo * ryo;
                if in_o && !in_i {
                    if b == Some(p.decor.deep_stone) {
                        shell_n += 1;
                    } else if b == Some(p.air) {
                        open_n += 1;
                    }
                }
            }
        }
    }
    assert!(shell_n > 200, "shell_n={shell_n}");
    assert!(open_n <= 30, "unexpected wide breach open_n={open_n}");
}

#[test]
fn a8_salt_dome_has_banded_walls_and_central_pool() {
    let (seed, ch) = find_geode(true);
    let GeodeKind::SaltDome {
        radii: (rx, ry, rz),
    } = ch.kind
    else {
        unreachable!()
    };
    let (cx, fy, cz) = ch.center;
    let (lo, hi) = (
        (cx - rx - 3, fy - 2, cz - rz - 3),
        (cx + rx + 3, fy + ry + 3, cz + rz + 3),
    );
    let (gen, map) = render_box(seed, lo, hi, CaveBlocksV2::default());
    let p = gen.ctx().palette;
    let mut mats = BTreeSet::new();
    let mut water_n = 0usize;
    for z in lo.2..=hi.2 {
        for x in lo.0..=hi.0 {
            if get_block(&map, (x, fy - 1, z)) == Some(p.water) {
                water_n += 1;
            }
            for y in fy..=hi.1 {
                if let Some(b) = get_block(&map, (x, y, z)) {
                    if b == p.decor.sandstone || b == p.decor.limestone {
                        mats.insert(b);
                    }
                }
            }
        }
    }
    assert!(water_n >= 10, "water_n={water_n}");
    assert!(
        mats.contains(&p.decor.sandstone) && mats.contains(&p.decor.limestone),
        "mats={mats:?}"
    );
}

#[test]
fn a9_thermal_has_hollow_vents_sinter_water_and_basalt_zone() {
    let (seed, tc) = find_thermal();
    let (cx, fy, cz) = tc.center;
    let (len, hw, height) = tc.dims;
    let pad = len / 2 + hw + 6;
    let (lo, hi) = (
        (cx - pad, fy - 5, cz - pad),
        (cx + pad, fy + height + 5, cz + pad),
    );
    let (gen, map) = render_box(seed, lo, hi, CaveBlocksV2::default());
    let p = gen.ctx().palette;
    assert!(tc.vents.len() >= 3);
    for v in &tc.vents {
        let mut bore_ok = false;
        for z in lo.2..=hi.2 {
            for x in lo.0..=hi.0 {
                if tc.project(x, z) == v.pos {
                    for dy in 1..v.height - 1 {
                        assert_eq!(
                            get_block(&map, (x, fy + dy, z)),
                            Some(p.air),
                            "vent bore blocked"
                        );
                    }
                    let core = get_block(&map, (x, fy - 1, z));
                    assert_eq!(core, Some(if v.core.1 { p.lava.source } else { p.air }));
                    bore_ok = true;
                }
            }
        }
        assert!(bore_ok, "vent center not projected");
    }
    let mut sinter_water = 0usize;
    let mut basalt_zone = 0usize;
    for (slab, _) in map.values() {
        let (ox, oy, oz) = slab.origin();
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                for y in oy..oy + SIZE {
                    let b = slab.get(x, y, z);
                    if b == Some(p.water) {
                        assert_eq!(get_block(&map, (x, y - 1, z)), Some(p.decor.limestone));
                        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            assert_ne!(get_block(&map, (x + dx, y, z + dz)), Some(p.air));
                        }
                        sinter_water += 1;
                    } else if b == Some(p.lava.basalt) {
                        basalt_zone += 1;
                    }
                }
            }
        }
    }
    assert!(sinter_water >= 20, "sinter_water={sinter_water}");
    assert!(basalt_zone >= 50, "basalt_zone={basalt_zone}");
}

#[test]
fn deep_chamber_pass_is_deterministic_across_orders_and_threads() {
    let gen = make_gen(42);
    let ctx = gen.ctx();
    let p = ctx.palette;
    let pass = DeepChamberPass::new();
    let bl = CaveBlocksV2::default();
    let coords: Vec<ChunkPos> = (0..2)
        .flat_map(|cy| (0..3).flat_map(move |cz| (0..3).map(move |cx| ChunkPos::new(cx, cy, cz))))
        .collect();
    let run_one = |pos: ChunkPos| {
        let mut slab = Slab::new(pos, p.stone);
        let (ox, _, oz) = slab.origin();
        let mut mask = CaveMask::empty();
        pass.apply_pass(
            &ctx,
            ZoneParams::sample(ctx.seed, ox + 8, oz + 8),
            &bl,
            &mut mask,
            &mut slab,
        );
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
