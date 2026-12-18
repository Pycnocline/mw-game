//! 熔岩：只出现在深层洞穴里，水遇熔岩按规则生成岩石。

mod common;
use common::{make, region};
use mw_world::{
    BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, FluidSim, Registry, World,
    AIR,
};
use mw_worldgen::{Palette, WorldGen};

#[test]
fn lava_fills_only_deep_cave_air() {
    let mut total = 0;
    for seed in [1, 2, 3] {
        let g = make(seed);
        for pos in region() {
            let c = g.generate(pos);
            for (l, b) in c.iter() {
                if b == g.palette.lava.source {
                    let y = i64::from(pos.y) * 16 + i64::from(l.y);
                    assert!((1..=mw_worldgen::lava::LAKE_TOP).contains(&y), "y={y}");
                    total += 1;
                }
            }
        }
    }
    assert!(total > 200, "深层洞穴里应有熔岩：{total}");
}

#[test]
fn lava_is_a_slow_fluid_that_does_not_make_new_sources() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let info = reg.fluid(p.lava.source).unwrap();
    let kind = reg.fluid_kind(info.kind).unwrap();
    let water = reg.fluid_kind(reg.fluid(p.water).unwrap().kind).unwrap();
    assert_eq!((kind.max_flow, water.max_flow), (3, 7));
    assert!(kind.tick_interval >= 5 * water.tick_interval.min(6));
    assert!(!kind.infinite && water.infinite);
    assert!(reg.fluid_block(info.kind, 3).is_some());
}

fn arena(reg: &Registry, p: &Palette) -> (World, FluidSim) {
    let _ = reg;
    let mut w = World::new();
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for z in 0..16 {
        for x in 0..16 {
            w.set_block(BlockPos::new(x, 4, z), p.stone);
        }
    }
    w.drain_events();
    (w, FluidSim::new())
}

fn settle(w: &mut World, sim: &mut FluidSim, reg: &Registry, now: &mut u64, ticks: u64) {
    for _ in 0..ticks {
        *now += 1;
        let ev = w.drain_events();
        sim.process_events(w, reg, &ev, *now);
        sim.step(w, reg, *now, 4096);
    }
}

#[test]
fn water_turns_a_lava_source_into_volcanic_glass() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let (mut w, mut sim) = arena(&reg, &p);
    let mut now = 0;
    w.set_block(BlockPos::new(8, 5, 8), p.lava.source);
    w.set_block(BlockPos::new(9, 5, 8), p.water);
    settle(&mut w, &mut sim, &reg, &mut now, 200);
    assert_eq!(w.block(BlockPos::new(8, 5, 8)), Some(p.lava.glass));
}

#[test]
fn water_turns_flowing_lava_into_cooled_basalt() {
    let mut reg = Registry::new();
    let p = Palette::register(&mut reg).unwrap();
    let (mut w, mut sim) = arena(&reg, &p);
    let mut now = 0;
    w.set_block(BlockPos::new(8, 5, 8), p.lava.source);
    settle(&mut w, &mut sim, &reg, &mut now, 200);
    let flow = BlockPos::new(9, 5, 8);
    assert!(
        reg.fluid(w.block(flow).unwrap()).is_some(),
        "熔岩向四周流开"
    );
    w.set_block(BlockPos::new(11, 5, 8), p.water);
    settle(&mut w, &mut sim, &reg, &mut now, 300);
    assert_eq!(w.block(BlockPos::new(10, 5, 8)), Some(p.lava.basalt));
}

#[test]
fn the_lava_stage_sits_right_after_the_caves() {
    let g: WorldGen = make(1);
    let names = g.stage_names();
    let at = names.iter().position(|n| *n == "caves").unwrap();
    assert_eq!(names[at + 1], "lava");
    assert_ne!(AIR, g.palette.lava.source);
}
