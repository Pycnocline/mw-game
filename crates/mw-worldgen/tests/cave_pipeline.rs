//! `#2803` 次级隧道保护、跨区块底面重力托底、封顶门控与固定槽位顺序测试。

use mw_world::{ChunkPos, Coord, Registry};
use std::sync::{Arc, Mutex};

use mw_worldgen::access::{ChunkAccess, Slab, SIZE};
use mw_worldgen::cave_graph::{
    is_minor_tunnel, minor_tunnel_open, neighborhood_edges, point_in_corridor, sample_edge_points,
    REGION,
};
use mw_worldgen::cave_mask::CaveMask;
use mw_worldgen::cave_pipeline::{
    can_carve_at, eval_open, harden_chunk_bottom, CavePassSlot, CavePipelineSlots, CaveStageV2,
    GraphCorridorPass,
};
use mw_worldgen::cave_zones::{CaveZone, ZoneParams};
use mw_worldgen::generator::GenCtx;
use mw_worldgen::portals::{NoPortals, PortalSource, PortalSpec};
use mw_worldgen::v2_dispatch::{CaveBlocksV2, CavePass};
use mw_worldgen::{Palette, Stage, WorldGen};

fn make_gen(seed: i64) -> WorldGen {
    let mut reg = Registry::new();
    WorldGen::standard(seed, Palette::register(&mut reg).unwrap())
}

#[test]
fn minor_tunnels_respect_deep_floor_and_protection_flags() {
    assert!(!minor_tunnel_open(9, CaveZone::Deep, 0, 0));
    assert!(minor_tunnel_open(10, CaveZone::Deep, 0, 0));
    assert!(minor_tunnel_open(9, CaveZone::MidKarst, 0, 0));
    assert!(!minor_tunnel_open(10, CaveZone::Deep, 8, 0));

    let gen = make_gen(17);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let mut found = None;
    'search: for y in 12..32 {
        for z in 0..48 {
            for x in 0..48 {
                if is_minor_tunnel(ctx.seed, CaveZone::MidKarst, x, y, z) {
                    found = Some((x, y, z));
                    break 'search;
                }
            }
        }
    }
    let (fx, fy, fz) = found.expect("minor tunnel voxel");
    let pos = ChunkPos::new(
        (fx / SIZE) as Coord,
        (fy / SIZE) as Coord,
        (fz / SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, pal.stone);
    let (ox, oy, oz) = slab.origin();
    let mut mask = CaveMask::empty();
    mask.add_flags(
        (fx - ox) as usize,
        (fy - oy) as usize,
        (fz - oz) as usize,
        CaveMask::FLAG_LINED,
    );
    let zone = ZoneParams::sample(ctx.seed, ox + SIZE / 2, oz + SIZE / 2);
    GraphCorridorPass::new().apply_pass(&ctx, zone, &CaveBlocksV2::default(), &mut mask, &mut slab);
    assert_eq!(slab.get(fx, fy, fz), Some(pal.stone));
}

#[test]
fn bottom_gravity_blocks_are_hardened_above_theoretical_openings() {
    let gen = make_gen(42);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let mut target = None;
    'outer: for r in neighborhood_edges(ctx.seed, 0, 0) {
        let pts = sample_edge_points(&r);
        for &[x, y, z] in &pts {
            let oy = (y.div_euclid(SIZE) + 1) * SIZE;
            if oy > 16 && oy < 48 && point_in_corridor(&r.edge, &pts, x, oy - 1, z, 0) {
                let zone = ZoneParams::sample(ctx.seed, x, z);
                if eval_open(&ctx, &NoPortals, zone, x, oy - 1, z) {
                    target = Some((x, oy, z));
                    break 'outer;
                }
            }
        }
    }
    let (tx, oy, tz) = target.unwrap_or_else(|| {
        for cy in 1..3_i64 {
            for z in 0..REGION {
                for x in 0..REGION {
                    let zone = ZoneParams::sample(ctx.seed, x, z);
                    if eval_open(&ctx, &NoPortals, zone, x, cy * SIZE - 1, z) {
                        return (x, cy * SIZE, z);
                    }
                }
            }
        }
        panic!("expected chunk-boundary opening");
    });
    let pos = ChunkPos::new(
        tx.div_euclid(SIZE) as Coord,
        oy.div_euclid(SIZE) as Coord,
        tz.div_euclid(SIZE) as Coord,
    );
    let mut slab = Slab::new(pos, pal.stone);
    let zone = ZoneParams::sample(
        ctx.seed,
        slab.origin().0 + SIZE / 2,
        slab.origin().2 + SIZE / 2,
    );
    for (falling, solid) in [
        (pal.sand, pal.decor.sandstone),
        (pal.red_sand, pal.decor.sandstone),
        (pal.gravel, pal.stone),
    ] {
        slab.set(tx, oy, tz, falling);
        assert!(harden_chunk_bottom(&ctx, &NoPortals, zone, &mut slab) >= 1);
        assert_eq!(slab.get(tx, oy, tz), Some(solid));
    }
}

struct UnlockOne {
    x: i64,
    z: i64,
    unlock_y: i64,
}

impl PortalSource for UnlockOne {
    fn portals_in(&self, _ctx: &GenCtx, _x0: i64, _z0: i64, _x1: i64, _z1: i64) -> Vec<PortalSpec> {
        Vec::new()
    }
    fn roof_unlock_y(&self, _ctx: &GenCtx, x: i64, z: i64) -> Option<i64> {
        (x == self.x && z == self.z).then_some(self.unlock_y)
    }
}

#[test]
fn roof_cap_holds_on_non_portal_columns_and_slots_run_in_order() {
    let gen = make_gen(42);
    let ctx = gen.ctx();
    let pal = ctx.palette;
    let stage = CaveStageV2::standard(CaveBlocksV2::default(), Arc::new(NoPortals));
    let mut slab = Slab::new(ChunkPos::new(4, 4, 4), pal.stone);
    stage.apply(&ctx, &mut slab);
    let (ox, oy, oz) = slab.origin();
    for z in oz..oz + SIZE {
        for x in ox..ox + SIZE {
            let surf = ctx.height.surface(ctx.seed, x, z);
            for y in (surf - 3).max(oy)..oy + SIZE {
                assert_eq!(slab.get(x, y, z), Some(pal.stone));
            }
        }
    }
    let surf = ctx.height.surface(ctx.seed, ox, oz);
    let unlock = UnlockOne {
        x: ox,
        z: oz,
        unlock_y: surf - 2,
    };
    assert!(can_carve_at(&ctx, &unlock, ox, surf - 1, oz, surf));
    assert!(!can_carve_at(&ctx, &NoPortals, ox, surf - 1, oz, surf));

    struct Trace(&'static str, Arc<Mutex<Vec<&'static str>>>);
    impl CavePass for Trace {
        fn name(&self) -> &'static str {
            self.0
        }
        fn apply_pass(
            &self,
            _: &GenCtx,
            _: ZoneParams,
            _: &CaveBlocksV2,
            _: &mut CaveMask,
            _: &mut dyn ChunkAccess,
        ) {
            self.1.lock().unwrap().push(self.0);
        }
    }
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut b = CavePipelineSlots::standard(CaveBlocksV2::default(), Arc::new(NoPortals));
    for (slot, label) in [
        (CavePassSlot::Decor6a, "6a"),
        (CavePassSlot::Deep5b, "5b"),
        (CavePassSlot::Hall4b, "4b"),
        (CavePassSlot::Deep5c, "5c"),
        (CavePassSlot::Hall4c, "4c"),
        (CavePassSlot::Deep5a, "5a"),
    ] {
        b = b.with_slot(slot, Box::new(Trace(label, Arc::clone(&log))));
    }
    assert!(b.occupied(CavePassSlot::Graph4a) && b.occupied(CavePassSlot::Decor6a));
    let mut s2 = Slab::new(ChunkPos::new(0, 1, 0), pal.stone);
    let _ = b.build().run_passes(&ctx, &mut s2);
    assert_eq!(
        *log.lock().unwrap(),
        vec!["4b", "4c", "5a", "5b", "5c", "6a"]
    );
}
