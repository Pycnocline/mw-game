//! `#2805` 构造与生态洞穴原型定量验收测试（A3 塌陷穹顶与石桥、A4 断层富矿壁、A5 深根荧光菌穹）。

use std::sync::Arc;

use mw_world::{BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_graph::region_nodes;
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots};
use mw_worldgen::cave_tectonic::{
    build_fungal_vault, dome_for_node, fault_for_node, faults_in_aabb, CollapseDome,
    FaultOreBoostStage, FaultPlane, FungalVault, TectonicFungalPass, A4_ORE_WALL_DEPTH,
};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::decor::Flora;
use mw_worldgen::generator::GenCtx;
use mw_worldgen::portals::NoPortals;
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen};

fn make_gen(seed: i64) -> (Registry, WorldGen) {
    let mut reg = Registry::new();
    let pal = Palette::register(&mut reg).unwrap();
    (reg, WorldGen::standard(seed, pal))
}

fn find_dome(ctx: &GenCtx) -> CollapseDome {
    (-6..=6)
        .flat_map(|rz| (-6..=6).flat_map(move |rx| region_nodes(ctx.seed, rx, rz)))
        .find_map(|n| {
            let s = ctx.height.surface(ctx.seed, n.x, n.z);
            (s >= 60).then(|| dome_for_node(ctx.seed, &n, s)).flatten()
        })
        .expect("A3 dome")
}

fn find_fault(ctx: &GenCtx) -> FaultPlane {
    (-6..=6)
        .flat_map(|rz| (-6..=6).flat_map(move |rx| region_nodes(ctx.seed, rx, rz)))
        .filter_map(|n| fault_for_node(ctx.seed, &n))
        .find(|fp| ctx.height.surface(ctx.seed, fp.px, fp.pz) >= 60)
        .expect("A4 fault")
}

fn find_vault(ctx: &GenCtx) -> FungalVault {
    (-10..=10)
        .flat_map(|rz| (-10..=10).flat_map(move |rx| region_nodes(ctx.seed, rx, rz)))
        .find_map(|n| {
            let s = ctx.height.surface(ctx.seed, n.x, n.z);
            (s >= 60)
                .then(|| build_fungal_vault(ctx.seed, &n, s))
                .flatten()
        })
        .expect("A5 vault")
}

#[test]
fn a3_dome_has_flat_protected_floor_headroom_and_stone_bridge() {
    let (_, gen) = make_gen(42);
    let (ctx, p, dome) = (gen.ctx(), gen.ctx().palette, find_dome(&gen.ctx()));
    assert!((26..=44).contains(&dome.y_floor) && (1..=2).contains(&dome.bridges.len()));
    assert!((16..=32).contains(&dome.rx) && (16..=32).contains(&dome.rz));
    assert!((18..=28).contains(&dome.ry));

    let (pass, blocks) = (TectonicFungalPass::new(), CaveBlocksV2::default());
    let (mut flat_y, mut bridge_n, mut air_n) = (Vec::new(), 0usize, 0i64);
    let rng = |a: i64, b: i64| a.div_euclid(SIZE)..=b.div_euclid(SIZE);
    for cy in rng(dome.y_floor - 2, dome.y_floor + dome.ry + 2) {
        for cz in rng(dome.cz - dome.rz - 4, dome.cz + dome.rz + 4) {
            for cx in rng(dome.cx - dome.rx - 4, dome.cx + dome.rx + 4) {
                let mut slab = Slab::new(
                    ChunkPos::new(cx as Coord, cy as Coord, cz as Coord),
                    p.stone,
                );
                let (mut mask, (ox, oy, oz)) = (CaveMask::empty(), slab.origin());
                let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
                pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
                for z in oz..oz + SIZE {
                    for x in ox..ox + SIZE {
                        let (dx, dz) = (x - dome.cx, z - dome.cz);
                        let (lx, lz, fy) = ((x - ox) as usize, (z - oz) as usize, dome.y_floor - 1);
                        if dx * dx + dz * dz <= 144 && (oy..oy + SIZE).contains(&fy) {
                            let ly = (fy - oy) as usize;
                            assert_ne!(slab.get(x, fy, z), Some(p.air));
                            assert!(mask.flags(lx, ly, lz) & CaveMask::FLAG_PROTECT != 0);
                            flat_y.push(fy);
                        }
                        for y in oy..oy + SIZE {
                            let ly = (y - oy) as usize;
                            if x == dome.cx
                                && z == dome.cz
                                && y >= dome.y_floor
                                && slab.get(x, y, z) == Some(p.air)
                            {
                                air_n += 1;
                            }
                            if dome.is_bridge(x, y, z) && slab.get(x, y, z) != Some(p.air) {
                                assert!(mask.flags(lx, ly, lz) & CaveMask::FLAG_PROTECT != 0);
                                bridge_n += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(flat_y.iter().max().unwrap() - flat_y.iter().min().unwrap() <= 1);
    assert!(flat_y.len() > 400 && air_n >= 10 && bridge_n > 20);
    for b in &dome.bridges {
        assert!((2..=3).contains(&b.radius) && b.pts[b.pts.len() / 2][1] >= dome.y_floor + 8);
    }
}

#[test]
fn a4_fault_has_displaced_strata_and_boosted_ore_wall() {
    let (_, gen) = make_gen(77);
    let (ctx, p, fp) = (gen.ctx(), gen.ctx().palette, find_fault(&gen.ctx()));
    let norm2 = fp.nx * fp.nx + fp.ny * fp.ny + fp.nz * fp.nz;
    assert!((990_000..=1_010_000).contains(&norm2) && (174..=500).contains(&fp.ny.abs()));
    assert!((40..=100).contains(&fp.half_len) && (3..=7).contains(&fp.half_w));
    assert!((4..=9).contains(&fp.throw_y));
    assert!(fp.strata_y(30, fp.half_w) - fp.strata_y(30, -fp.half_w) >= 4);

    let (pass, boost, blocks) = (
        TectonicFungalPass::new(),
        FaultOreBoostStage::new(),
        CaveBlocksV2::default(),
    );
    let (mut wall_total, mut wall_ores, mut ctrl_ores, mut seen) =
        (0usize, 0usize, 0usize, [false; 8]);
    let (bcx, bcz) = (fp.px.div_euclid(SIZE), fp.pz.div_euclid(SIZE));
    for cz in bcz - 2..=bcz + 2 {
        for cx in bcx - 2..=bcx + 2 {
            for cy in 1..=3 {
                let mut slab = Slab::new(ChunkPos::new(cx as Coord, cy, cz as Coord), p.stone);
                let (mut mask, (ox, oy, oz)) = (CaveMask::empty(), slab.origin());
                let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
                pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
                let mut prot = mask.clone();
                prot.add_flags(0, 0, 0, CaveMask::FLAG_PROTECT);
                prot.add_flags(1, 0, 0, CaveMask::FLAG_LINED);
                let (b0, b1) = (slab.get(ox, oy, oz), slab.get(ox + 1, oy, oz));
                slab.set(ox + 3, oy, oz, p.water);
                boost.apply_with_mask(&ctx, Some(&prot), &mut slab);
                assert_eq!(
                    (
                        slab.get(ox, oy, oz),
                        slab.get(ox + 1, oy, oz),
                        slab.get(ox + 3, oy, oz)
                    ),
                    (b0, b1, Some(p.water))
                );
                for z in oz..oz + SIZE {
                    for x in ox..ox + SIZE {
                        if fp.strike_t(x, z).abs() > fp.half_len {
                            continue;
                        }
                        for y in oy.max(12)..=(oy + SIZE - 1).min(56) {
                            let (ad, b) = (
                                fp.signed_distance(ctx.seed, x, y, z).abs(),
                                slab.get(x, y, z).unwrap(),
                            );
                            if (fp.half_w..=fp.half_w + A4_ORE_WALL_DEPTH).contains(&ad)
                                && b != p.air
                                && b != p.water
                            {
                                wall_total += 1;
                                if let Some(idx) = p.ore.iter().position(|&o| o == b) {
                                    wall_ores += 1;
                                    seen[idx] = true;
                                }
                            } else if ad > fp.half_w + 10 && p.ore.contains(&b) {
                                ctrl_ores += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wall_total > 100 && wall_ores * 100 / wall_total >= 8 && ctrl_ores == 0);
    assert!(seen.iter().filter(|&&v| v).count() >= 4);
    assert!(!faults_in_aabb(ctx.seed, fp.px, fp.py, fp.pz, fp.px, fp.py, fp.pz).is_empty());
}

#[test]
fn a5_vault_has_three_continuous_roots_and_bioluminescent_flora() {
    let (reg, gen) = make_gen(123);
    let (ctx, p, vault) = (gen.ctx(), gen.ctx().palette, find_vault(&gen.ctx()));
    assert!(ZoneParams::sample(ctx.seed, vault.cx, vault.cz).hydro >= 35);
    assert!((3..=6).contains(&vault.roots.len()));
    for r in &vault.roots {
        assert_eq!(
            (
                r.slice(r.y_bot).2,
                r.slice(r.y_top).2,
                r.slice((r.y_bot + r.y_top) / 2).2
            ),
            (3, 3, 1)
        );
    }
    let (gf, sb) = (
        p.decor.flora(Flora::GlowFern),
        p.decor.flora(Flora::SporeBulb),
    );
    assert!(
        (2..=5).contains(&reg.def(gf).unwrap().emission)
            && (2..=5).contains(&reg.def(sb).unwrap().emission)
    );

    let (pass, blocks) = (TectonicFungalPass::new(), CaveBlocksV2::default());
    let (mut glow_n, mut root_n) = (0usize, 0usize);
    let rng = |a: i64, b: i64| a.div_euclid(SIZE)..=b.div_euclid(SIZE);
    for cy in rng(vault.cy - vault.ry - 2, vault.cy + vault.ry + 2) {
        for cz in rng(vault.cz - vault.rz - 2, vault.cz + vault.rz + 2) {
            for cx in rng(vault.cx - vault.rx - 2, vault.cx + vault.rx + 2) {
                let mut slab = Slab::new(
                    ChunkPos::new(cx as Coord, cy as Coord, cz as Coord),
                    p.stone,
                );
                let (mut mask, (ox, oy, oz)) = (CaveMask::empty(), slab.origin());
                let zone = ZoneParams::sample(ctx.seed, ox + 8, oz + 8);
                pass.apply_pass(&ctx, zone, &blocks, &mut mask, &mut slab);
                for z in oz..oz + SIZE {
                    for y in oy..oy + SIZE {
                        for x in ox..ox + SIZE {
                            let b = slab.get(x, y, z).unwrap();
                            if b == gf || b == sb {
                                glow_n += 1;
                            }
                            if vault.is_root(x, y, z) && b != p.air {
                                root_n += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(root_n >= 60 && glow_n > 0);
}

#[test]
fn slot_4c_pipeline_is_order_independent() {
    let (_, gen) = make_gen(2026);
    let (ctx, p) = (gen.ctx(), gen.ctx().palette);
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals))
        .with_slot(CavePassSlot::Hall4c, Box::new(TectonicFungalPass::new()))
        .build();
    let boost = FaultOreBoostStage::new();
    let coords: Vec<ChunkPos> = (0..4)
        .flat_map(|z| (0..4).flat_map(move |x| (1..=2).map(move |y| ChunkPos::new(x, y, z))))
        .collect();
    let run = |order: &[ChunkPos]| {
        let mut out: Vec<_> = order
            .iter()
            .map(|&pos| {
                let mut slab = Slab::new(pos, p.stone);
                let mask = pipe.run_passes(&ctx, &mut slab);
                boost.apply_with_mask(&ctx, Some(&mask), &mut slab);
                (pos, digest(&slab.chunk))
            })
            .collect();
        out.sort_by_key(|(pos, _)| (pos.x, pos.y, pos.z));
        out
    };
    let forward = run(&coords);
    let mut rev = coords.clone();
    rev.reverse();
    assert_eq!(forward, run(&rev));
    let mut inter: Vec<_> = coords
        .iter()
        .step_by(2)
        .chain(coords.iter().skip(1).step_by(2))
        .copied()
        .collect();
    inter.rotate_left(3);
    assert_eq!(forward, run(&inter));
}
