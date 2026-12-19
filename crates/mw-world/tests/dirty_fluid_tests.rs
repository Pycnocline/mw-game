//! PR 1 对照测试：`set_block_with` 精确标光脏与 `FluidSim` 无损过滤、批量卸载清理。

use std::collections::BTreeSet;

use mw_world::*;

const STONE: BlockId = BlockId(1);
const COBBLE: BlockId = BlockId(2);
const GLASS: BlockId = BlockId(3);
const GLOW: BlockId = BlockId(4);
const GLOW_ALT: BlockId = BlockId(5);

fn setup() -> (Registry, u8) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid("base:cobble", 2)).unwrap();
    let mut glass = BlockDef::solid("base:glass", 3);
    (glass.opaque, glass.translucent) = (false, true);
    reg.register(glass).unwrap();
    let mut glow = BlockDef::solid("base:glow", 4);
    glow.emission = 14;
    reg.register(glow).unwrap();
    let mut glow_alt = BlockDef::solid("base:glow_alt", 5);
    glow_alt.emission = 14;
    reg.register(glow_alt).unwrap();
    let water = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    (reg, water)
}

fn base_world() -> World {
    let mut w = World::new();
    for z in -1..=1 {
        for x in -1..=1 {
            w.insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(STONE));
            w.insert_chunk(ChunkPos::new(x, 0, z), Chunk::default());
            w.insert_chunk(ChunkPos::new(x, 1, z), Chunk::default());
        }
    }
    w
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

#[test]
fn set_block_with_only_dirties_when_optical_props_change() {
    let (reg, water) = setup();
    let mut w = base_world();
    FloodLight.update(&mut w, &reg);
    let pos = BlockPos::new(4, 2, 4);
    let cp = pos.chunk();

    // 不透明实心换成另一不透明实心：不标光脏，不递增修订号，但仍标网格脏并记录修改。
    w.set_block_with(pos, STONE, &reg);
    w.take_light_dirty();
    w.take_dirty();
    w.take_modified();
    let rev0 = w.light_revision(cp);
    w.set_block_with(pos, COBBLE, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev0);
    assert!(w.is_modified(cp));
    assert!(w.take_dirty().contains(&cp));

    // 水的两种液位光学属性均为 (false, 0, 1)：互换不标光脏、不递增修订号。
    let w8 = reg.fluid_block(water, 8).unwrap();
    let w6 = reg.fluid_block(water, 6).unwrap();
    w.set_block_with(pos, w8, &reg);
    assert!(w.light_dirty(cp));
    w.take_light_dirty();
    let rev_w = w.light_revision(cp);
    w.set_block_with(pos, w6, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev_w);

    // 空气 <-> 水会改变 light_filter (0 <-> 1)，必须标光脏并递增修订号。
    w.set_block_with(pos, AIR, &reg);
    assert!(w.light_dirty(cp));
    assert!(w.light_revision(cp) > rev_w);
    w.take_light_dirty();

    // 同发光等级方块互换不标光脏。
    w.set_block_with(pos, GLOW, &reg);
    assert!(w.light_dirty(cp));
    w.take_light_dirty();
    let rev_g = w.light_revision(cp);
    w.set_block_with(pos, GLOW_ALT, &reg);
    assert!(!w.light_dirty(cp));
    assert_eq!(w.light_revision(cp), rev_g);
}

#[test]
fn set_block_with_matches_conservative_light_under_random_edits() {
    let (reg, water) = setup();
    let water_src = reg.fluid_block(water, 8).unwrap();
    let palette = [AIR, STONE, COBBLE, GLASS, GLOW, GLOW_ALT, water_src];
    let w5 = reg.fluid_block(water, 5).unwrap();
    let w2 = reg.fluid_block(water, 2).unwrap();
    let palette = [&palette[..], &[w5, w2]].concat();

    let mut w_opt = base_world();
    let mut w_ref = base_world();
    for x in 0..8 {
        for z in 0..8 {
            w_opt.set_block_with(BlockPos::new(x, 3, z), water_src, &reg);
            w_ref.set_block(BlockPos::new(x, 3, z), water_src);
        }
    }
    w_opt.set_block_with(BlockPos::new(8, 3, 4), STONE, &reg);
    w_ref.set_block(BlockPos::new(8, 3, 4), STONE);
    FloodLight.update(&mut w_opt, &reg);
    FloodLight.update(&mut w_ref, &reg);
    let mut rng = Rng(0x1076_0001_CAFE_BABE);
    for step in 0..240 {
        let (x, y, z) = (
            (rng.next() % 20) as i32 - 4,
            (rng.next() % 10) as i32 - 2,
            (rng.next() % 20) as i32 - 4,
        );
        let p = BlockPos::new(x, y, z);
        let id = palette[(rng.next() as usize) % palette.len()];
        w_opt.set_block_with(p, id, &reg);
        w_ref.set_block(p, id);
        if step % 16 == 15 {
            FloodLight.update(&mut w_opt, &reg);
            FloodLight.update(&mut w_ref, &reg);
            let mut chunks: Vec<_> = w_ref.loaded().collect();
            chunks.sort();
            for cp in chunks {
                let (a, b) = (w_opt.light_chunk(cp), w_ref.light_chunk(cp));
                assert_eq!(
                    a.map(|l| l.to_vec()),
                    b.map(|l| l.to_vec()),
                    "{step} {cp:?}"
                );
            }
        }
    }
}

#[test]
fn fluid_dry_edit_skips_enqueue_while_adjacent_and_floor_edits_flow() {
    let mut w = base_world();
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let mut sim = FluidSim::new();
    w.set_block_with(BlockPos::new(-10, 5, -10), STONE, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    assert_eq!(sim.pending(), 0);
    for (x, z) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
        w.set_block_with(BlockPos::new(x, 0, z), STONE, &reg);
    }
    w.set_block_with(BlockPos::new(0, 0, 0), src, &reg);
    let _ = w.drain_events();
    w.set_block_with(BlockPos::new(1, 0, 0), AIR, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    assert!(sim.pending() > 0);
    for t in 0..100 {
        sim.step(&mut w, &reg, t, usize::MAX);
    }
    assert!(fluid_at(&w, &reg, BlockPos::new(1, 0, 0)).is_some());

    // 在两个相邻水源斜下方铺设实心垫底，必须形成无限水源。
    let mut w2 = base_world();
    let mut sim2 = FluidSim::new();
    for (x, y, id) in [(4, 0, STONE), (6, 0, STONE), (4, 1, src), (6, 1, src)] {
        w2.set_block_with(BlockPos::new(x, y, 5), id, &reg);
    }
    let _ = w2.drain_events();
    w2.set_block_with(BlockPos::new(5, 0, 5), STONE, &reg);
    let ev2 = w2.drain_events();
    sim2.process_events(&w2, &reg, &ev2, 0);
    for t in 0..100 {
        sim2.step(&mut w2, &reg, t, usize::MAX);
    }
    let lvl = fluid_at(&w2, &reg, BlockPos::new(5, 1, 5)).map(|f| f.level);
    assert_eq!(lvl, Some(FluidInfo::SOURCE));
}

fn run_to_settle(w: &mut World, sim: &mut FluidSim, reg: &Registry, now: &mut u64, ticks: usize) {
    for _ in 0..ticks {
        sim.step(w, reg, *now, usize::MAX);
        *now += 1;
    }
}

#[test]
fn fluid_new_enqueue_matches_unfiltered_enqueue_under_random_edits() {
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let (mut w_new, mut w_ref) = (base_world(), base_world());
    let (mut sim_new, mut sim_ref) = (FluidSim::new(), FluidSim::new());
    let chunks: Vec<ChunkPos> = w_ref.loaded().collect();
    let (mut rng, mut now) = (Rng(0xF101_D510_1076_0001), 0u64);
    for _ in 0..80 {
        let (x, y) = ((rng.next() % 14) as i32 - 3, (rng.next() % 4) as i32);
        let p = BlockPos::new(x, y, (rng.next() % 14) as i32 - 3);
        let id = [AIR, STONE, src, src][(rng.next() % 4) as usize];
        w_new.set_block_with(p, id, &reg);
        w_ref.set_block(p, id);
        let ev_new = w_new.drain_events();
        let _ = w_ref.drain_events();
        sim_new.process_events(&w_new, &reg, &ev_new, now);
        for &cp in &chunks {
            sim_ref.notify_chunk(&w_ref, &reg, cp, now);
        }
        let mut t2 = now;
        run_to_settle(&mut w_new, &mut sim_new, &reg, &mut now, 6);
        run_to_settle(&mut w_ref, &mut sim_ref, &reg, &mut t2, 6);
    }
    let mut t2 = now;
    run_to_settle(&mut w_new, &mut sim_new, &reg, &mut now, 200);
    run_to_settle(&mut w_ref, &mut sim_ref, &reg, &mut t2, 200);
    let mut seen: BTreeSet<ChunkPos> = w_ref.loaded().collect();
    seen.extend(w_new.loaded());
    for cp in seen {
        for i in 0..CHUNK_VOLUME {
            let lp = LocalPos::from_index(i);
            let a = w_new.chunk(cp).unwrap().get(lp);
            let b = w_ref.chunk(cp).unwrap().get(lp);
            assert_eq!(a, b, "chunk {cp:?} local {lp:?}");
        }
    }
}

#[test]
fn fluid_unload_cleans_due_without_notifying_neighbors_and_step_skips_unloaded_before_budget() {
    let (reg, water) = setup();
    let src = reg.fluid_block(water, 8).unwrap();
    let mut w = base_world();
    let mut sim = FluidSim::new();

    // 在 (0, 0, 0) 边界 x=15 放水源，并在 (1, 0, 0) 放水源产生待更新项。
    w.set_block_with(BlockPos::new(15, 0, 5), src, &reg);
    w.set_block_with(BlockPos::new(16, 0, 5), src, &reg);
    w.set_block_with(BlockPos::new(18, 0, 5), src, &reg);
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 0);
    let pending_before = sim.pending();
    assert!(pending_before > 0);

    // 卸载 (1, 0, 0)：批量清理其 due 项，不通知邻区块 (0, 0, 0)。
    w.remove_chunk(ChunkPos::new(1, 0, 0));
    let ev = w.drain_events();
    sim.process_events(&w, &reg, &ev, 1);
    assert!(sim.pending() < pending_before);
    // 边界水源保留不变。
    assert_eq!(w.block(BlockPos::new(15, 0, 5)), Some(src));

    // 若直接移除区块但未调用 process_events，step 应先跳过已卸载项再计入 budget。
    let mut w2 = base_world();
    let mut sim2 = FluidSim::new();
    w2.set_block_with(BlockPos::new(17, 0, 5), src, &reg);
    w2.set_block_with(BlockPos::new(2, 0, 5), src, &reg);
    let ev2 = w2.drain_events();
    sim2.process_events(&w2, &reg, &ev2, 0);
    w2.remove_chunk(ChunkPos::new(1, 0, 0));
    // budget=1 必须先跳过已卸载区块的到期项，并立即推进 1 个已加载区块的变更格。
    let changed = sim2.step(&mut w2, &reg, 100, 1);
    assert_eq!(changed, 1);
    for t in 101..140 {
        sim2.step(&mut w2, &reg, t, 1);
    }
    assert!(fluid_at(&w2, &reg, BlockPos::new(3, 0, 5)).is_some());
    // 同批先卸载再重载时保留新排入项。
    let cp = ChunkPos::new(1, 0, 0);
    let mut w3 = base_world();
    let mut sim3 = FluidSim::new();
    let saved = w3.remove_chunk(cp).unwrap();
    w3.insert_chunk(cp, saved);
    w3.set_block_with(BlockPos::new(17, 0, 5), src, &reg);
    let ev3 = w3.drain_events();
    sim3.process_events(&w3, &reg, &ev3, 0);
    assert!(sim3.pending() > 0);
}
