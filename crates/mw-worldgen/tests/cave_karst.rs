//! `#2804` 喀斯特溶蚀系（A1 天坑竖井与落水洞 + A2 钙华阶梯溶洞）定量验收测试。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mw_world::{BlockId, ChunkPos, Coord, Registry};
use mw_worldgen::access::{digest, ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_graph::{region_nodes, CaveNode};
use mw_worldgen::cave_karst::{
    a1_spec_from_node, a1_spec_from_portal, a2_spec_from_node, atan2_int, KarstPass,
};
use mw_worldgen::cave_mask::{CaveKind, CaveMask};
use mw_worldgen::cave_pipeline::{CavePassSlot, CavePipelineSlots};
use mw_worldgen::cave_zones::ZoneParams;
use mw_worldgen::generator::GenCtx;
use mw_worldgen::portals::{DefaultPortals, NoPortals, PortalKind, PortalSource};
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, WorldGen, GENERATOR_VERSION};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

fn find_nodes(seed: i64, kind: CaveKind, limit: usize) -> Vec<CaveNode> {
    let mut out = Vec::new();
    for rz in -6..=6 {
        for rx in -6..=6 {
            for n in region_nodes(seed, rx, rz) {
                if n.kind == kind {
                    out.push(n);
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
    }
    out
}

type VoxelMap = BTreeMap<(i64, i64, i64), BlockId>;
type FlagMap = BTreeMap<(i64, i64, i64), u8>;

fn run_box(
    ctx: &GenCtx,
    pass: &dyn CavePass,
    blocks: &CaveBlocksV2,
    box_min: (i64, i64, i64),
    box_max: (i64, i64, i64),
) -> (VoxelMap, FlagMap) {
    let (mut voxels, mut flags) = (BTreeMap::new(), BTreeMap::new());
    let (cx0, cx1) = (box_min.0.div_euclid(SIZE), box_max.0.div_euclid(SIZE));
    let (cy0, cy1) = (box_min.1.div_euclid(SIZE), box_max.1.div_euclid(SIZE));
    let (cz0, cz1) = (box_min.2.div_euclid(SIZE), box_max.2.div_euclid(SIZE));
    let pal = ctx.palette;
    for cy in cy0..=cy1 {
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                let mut slab = Slab::new(
                    ChunkPos::new(cx as Coord, cy as Coord, cz as Coord),
                    pal.stone,
                );
                let (ox, oy, oz) = slab.origin();
                let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
                let mut mask = CaveMask::empty();
                pass.apply_pass(ctx, zone, blocks, &mut mask, &mut slab);
                for z in oz.max(box_min.2)..=(oz + SIZE - 1).min(box_max.2) {
                    for y in oy.max(box_min.1)..=(oy + SIZE - 1).min(box_max.1) {
                        for x in ox.max(box_min.0)..=(ox + SIZE - 1).min(box_max.0) {
                            let id = slab.get(x, y, z).unwrap();
                            voxels.insert((x, y, z), id);
                            let (lx, ly, lz) =
                                ((x - ox) as usize, (y - oy) as usize, (z - oz) as usize);
                            flags.insert((x, y, z), mask.flags(lx, ly, lz));
                        }
                    }
                }
            }
        }
    }
    (voxels, flags)
}

#[test]
fn atan2_int_covers_full_circle_monotonically() {
    assert_eq!(atan2_int(0, 10), 0);
    assert_eq!(atan2_int(10, 10), 8);
    assert_eq!(atan2_int(10, 0), 16);
    assert_eq!(atan2_int(10, -10), 24);
    assert_eq!(atan2_int(0, -10), 32);
    assert_eq!(atan2_int(-10, -10), 40);
    assert_eq!(atan2_int(-10, 0), 48);
    assert_eq!(atan2_int(-10, 10), 56);
    for r in 0..64 {
        assert!((0..=63).contains(&atan2_int(r - 32, 17)));
    }
}

#[test]
fn a1_diameter_floor_passability_and_roof_cap_hold() {
    assert_eq!(GENERATOR_VERSION, 1);
    let gen = make_gen(12345);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let pass = KarstPass::new();
    let nodes = find_nodes(ctx.seed, CaveKind::A1Sinkhole, 24);
    assert!(nodes.len() >= 12);

    let (mut saw_spiral, mut saw_pool) = (false, false);
    for node in &nodes {
        let surf = ctx.height.surface(ctx.seed, node.x, node.z);
        let a = a1_spec_from_node(ctx.seed, node, surf);
        assert!((14..=34).contains(&(a.r0 * 2)));
        assert!(a.y_bot >= 10);
        for dy in [0, 3, 7] {
            let r = a.radius_at(ctx.seed, a.cx, a.y_bot + dy, a.cz);
            assert!((14..=34).contains(&(r * 2)));
        }
        let (voxels, flags) = run_box(
            &ctx,
            &pass,
            &CaveBlocksV2::default(),
            (a.cx - 18, a.y_bot - 1, a.cz - 18),
            (a.cx + 18, a.y_top + 4, a.cz + 18),
        );
        // 非入口 A1 绝不突破 surface - 4 封顶
        for (&(x, y, z), &id) in &voxels {
            let s = ctx.height.surface(ctx.seed, x, z);
            if y > s - 4 {
                assert_eq!(id, pal.stone, "non-portal A1 broke roof at ({x},{y},{z})");
            }
        }
        if a.depth() > 12 {
            let has_protected_stone = voxels.iter().any(|(&p, &id)| {
                p.1 >= a.y_bot
                    && p.1 <= a.y_top
                    && id == pal.stone
                    && (flags[&p] & CaveMask::FLAG_PROTECT) != 0
            });
            let max_water_depth = (a.cz - 18..=a.cz + 18)
                .flat_map(|z| (a.cx - 18..=a.cx + 18).map(move |x| (x, z)))
                .map(|(x, z)| {
                    (a.y_bot..=a.y_bot + 5)
                        .take_while(|&y| {
                            voxels.get(&(x, y, z)) == Some(&pal.water)
                                && (flags[&(x, y, z)] & CaveMask::FLAG_FLOODED) != 0
                        })
                        .count()
                })
                .max()
                .unwrap_or(0);
            if a.has_spiral {
                assert!(has_protected_stone, "missing spiral ledge for {a:?}");
                saw_spiral = true;
            } else {
                assert!(
                    max_water_depth >= 3,
                    "pool depth {max_water_depth} < 3 for {a:?}"
                );
                assert_eq!(voxels.get(&(a.cx, a.y_bot - 1, a.cz)), Some(&pal.stone));
                assert!((flags[&(a.cx, a.y_bot - 1, a.cz)] & CaveMask::FLAG_LINED) != 0);
                saw_pool = true;
            }
        }
        // 井口 3 格与岩架上禁置重力方块
        for (&p, &id) in &voxels {
            let falling = id == pal.sand || id == pal.red_sand || id == pal.gravel;
            if falling {
                assert!(p.1 < a.y_top - 3, "falling block near shaft mouth at {p:?}");
                assert_eq!(
                    flags[&p] & CaveMask::FLAG_PROTECT,
                    0,
                    "falling block on spiral ledge at {p:?}"
                );
            }
        }
    }
    assert!(saw_spiral && saw_pool, "expected both A1 variants");
}

#[test]
fn a1_aligned_with_sinkhole_portal_unlocks_roof_and_hardens_mouth() {
    let gen = make_gen(7);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let portals = Arc::new(DefaultPortals);
    let sink = portals
        .portals_in(&ctx, -600, -600, 600, 600)
        .into_iter()
        .find(|p| p.kind == PortalKind::Sinkhole)
        .expect("sinkhole portal");
    let a = a1_spec_from_portal(ctx.seed, &sink);
    assert!(a.portal_aligned && a.y_bot >= 10 && (14..=34).contains(&(a.r0 * 2)));

    let pass = KarstPass::with_portals(portals);
    let (voxels, _) = run_box(
        &ctx,
        &pass,
        &CaveBlocksV2::default(),
        (a.cx - 4, a.y_top - 3, a.cz - 4),
        (a.cx + 4, a.y_top, a.cz + 4),
    );
    let surf = ctx.height.surface(ctx.seed, a.cx, a.cz);
    let unlocked_air = voxels
        .iter()
        .any(|(&(_, y, _), &id)| y > surf - 4 && id == pal.air);
    assert!(unlocked_air, "portal-aligned A1 should break surface - 4");
}

#[test]
fn a2_has_monotonic_terraces_and_zero_leak_water() {
    let gen = make_gen(99);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let pass = KarstPass::new();
    let nodes = find_nodes(ctx.seed, CaveKind::A2Travertine, 12);
    assert!(nodes.len() >= 8);

    let custom_trav = pal.decor.sandstone;
    let blocks = CaveBlocksV2 {
        travertine: Some(custom_trav),
        ..CaveBlocksV2::default()
    };

    for node in &nodes {
        let surf = ctx.height.surface(ctx.seed, node.x, node.z);
        let a = a2_spec_from_node(ctx.seed, node, surf);
        let pad = a.length + a.half_width + 2;
        let (voxels, flags) = run_box(
            &ctx,
            &pass,
            &blocks,
            (a.x0 - pad, a.y_top - a.length / a.step_len - 2, a.z0 - pad),
            (a.x0 + pad, a.y_top + a.arch_height + 2, a.z0 + pad),
        );
        let mut water_levels = BTreeSet::new();
        for (&(x, y, z), &id) in &voxels {
            let s = ctx.height.surface(ctx.seed, x, z);
            if y > s - 4 {
                assert_eq!(id, pal.stone, "A2 broke roof cap at ({x},{y},{z})");
            }
            if id == pal.water {
                water_levels.insert(y);
                assert!((flags[&(x, y, z)] & CaveMask::FLAG_FLOODED) != 0);
                // 池底强制实心岩封底且置 FLAG_LINED
                assert_eq!(
                    voxels.get(&(x, y - 1, z)),
                    Some(&custom_trav),
                    "water floor not sealed at ({x},{y},{z})"
                );
                assert!((flags[&(x, y - 1, z)] & CaveMask::FLAG_LINED) != 0);
                // 四个水平邻边严禁出现空气（零泄漏）
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nb = voxels.get(&(x + dx, y, z + dz)).copied();
                    assert_ne!(
                        nb,
                        Some(pal.air),
                        "water leaks into air from ({x},{y},{z}) toward ({dx},{dz})"
                    );
                }
            }
        }
        assert!(
            water_levels.len() >= 3,
            "expected >= 3 terraced water levels, got {water_levels:?} for {a:?}"
        );
    }
}

#[test]
fn pipeline_order_independence_and_digest_match() {
    let gen = make_gen(2026);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let pipe = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals))
        .with_slot(CavePassSlot::Hall4b, Box::new(KarstPass::new()))
        .build();
    let mut coords = Vec::new();
    for cy in 1..4 {
        for cz in -1..2 {
            for cx in -1..2 {
                coords.push(ChunkPos::new(cx, cy, cz));
            }
        }
    }
    let run_one = |pos: ChunkPos| {
        let mut slab = Slab::new(pos, pal.stone);
        let _ = pipe.run_passes(&ctx, &mut slab);
        digest(&slab.chunk)
    };
    let forward: BTreeMap<_, _> = coords.iter().map(|&p| (p, run_one(p))).collect();
    let backward: BTreeMap<_, _> = coords.iter().rev().map(|&p| (p, run_one(p))).collect();
    assert_eq!(forward, backward);
}
