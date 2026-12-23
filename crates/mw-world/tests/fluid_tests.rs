use mw_world::*;

const STONE: BlockId = BlockId(1);
const OBSIDIAN: BlockId = BlockId(2);
const COBBLE: BlockId = BlockId(3);

struct Setup {
    reg: Registry,
    water: u8,
    lava: u8,
}

fn setup() -> Setup {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid("base:obsidian", 2)).unwrap();
    reg.register(BlockDef::solid("base:cobble", 3)).unwrap();
    let water = reg
        .register_fluid(FluidSpec {
            name: "base:water".into(),
            texture: 10,
            class: FluidClass::Water,
            max_flow: 7,
            tick_interval: 5,
            infinite: true,
            translucent: true,
            emission: 0,
            light_filter: 1,
        })
        .unwrap();
    let lava = reg
        .register_fluid(FluidSpec {
            name: "base:lava".into(),
            texture: 11,
            class: FluidClass::Lava,
            max_flow: 4,
            tick_interval: 20,
            infinite: false,
            translucent: false,
            emission: 15,
            light_filter: 2,
        })
        .unwrap();
    reg.set_fluid_contact(lava, water, OBSIDIAN, COBBLE)
        .unwrap();
    Setup { reg, water, lava }
}

/// 地面在 y = -1 以下的石头，上面是空气。
fn world() -> World {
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

fn put(w: &mut World, sim: &mut FluidSim, s: &Setup, kind: u8, pos: BlockPos, tick: u64) {
    w.set_block(pos, s.reg.fluid_block(kind, 8).unwrap());
    sim.notify(w, &s.reg, pos, tick);
}

fn settle(w: &mut World, sim: &mut FluidSim, s: &Setup, budget: usize) -> u64 {
    let mut t = 0;
    while sim.pending() > 0 && t < 2000 {
        sim.step(w, &s.reg, t, budget);
        t += 1;
    }
    t
}

fn level(w: &World, s: &Setup, x: i32, y: i32, z: i32) -> u8 {
    fluid_at(w, &s.reg, BlockPos::new(coord(x), coord(y), coord(z))).map_or(0, |f| f.level)
}

fn snapshot(w: &World) -> Vec<BlockId> {
    let mut v = Vec::new();
    for y in 0..8 {
        for z in -20..30 {
            for x in -20..30 {
                v.push(w.block_or_air(BlockPos::new(x, y, z)));
            }
        }
    }
    v
}

#[test]
fn registers_eight_blocks_per_kind() {
    let s = setup();
    assert_eq!(s.reg.fluid_block(s.water, 8), s.reg.lookup("base:water"));
    let f3 = s.reg.fluid_block(s.water, 3).unwrap();
    assert_eq!(
        s.reg.fluid(f3),
        Some(FluidInfo {
            kind: s.water,
            level: 3
        })
    );
    assert_eq!(s.reg.lookup("base:water_flow3"), Some(f3));
    assert!(s.reg.is_liquid(f3) && !s.reg.is_solid(f3));
    assert_eq!(s.reg.fluid_block(s.water, 9), None);
}

#[test]
fn source_spreads_seven_blocks_on_flat_ground() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(5, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    for d in 1..=7 {
        assert_eq!(level(&w, &s, 5 + d, 0, 5), 8 - d as u8, "距离 {d}");
    }
    assert_eq!(level(&w, &s, 13, 0, 5), 0);
    assert_eq!(level(&w, &s, 8, 0, 8), 2); // 曼哈顿距离 6
    assert_eq!(level(&w, &s, 5, 1, 5), 0);
}

#[test]
fn falls_down_a_drop_then_spreads_at_the_bottom() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(5, 6, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    for y in 0..6 {
        assert_eq!(level(&w, &s, 5, y, 5), 7, "落水柱 y={y}");
    }
    assert_eq!(level(&w, &s, 6, 0, 5), 6);
    // 空中的流体格不向旁边扩散。
    assert_eq!(level(&w, &s, 6, 3, 5), 0);
}

#[test]
fn pool_recedes_after_the_source_is_removed() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    let src = BlockPos::new(5, 0, 5);
    put(&mut w, &mut sim, &s, s.water, src, 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    w.set_block(src, AIR);
    sim.notify(&w, &s.reg, src, 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert!(snapshot(&w).iter().all(|&b| s.reg.fluid(b).is_none()));
}

#[test]
fn result_does_not_depend_on_budget_or_placement_order() {
    let s = setup();
    let spots = [
        BlockPos::new(2, 4, 2),
        BlockPos::new(9, 0, 3),
        BlockPos::new(4, 0, 11),
    ];
    let mut results = Vec::new();
    for (order, budget) in [([0, 1, 2], usize::MAX), ([2, 0, 1], 1), ([1, 2, 0], 7)] {
        let (mut w, mut sim) = (world(), FluidSim::new());
        for i in order {
            put(&mut w, &mut sim, &s, s.water, spots[i], 0);
        }
        settle(&mut w, &mut sim, &s, budget);
        results.push(snapshot(&w));
    }
    assert!(results[0] == results[1] && results[0] == results[2]);
}

#[test]
fn two_sources_make_an_infinite_pool_but_lava_stays_finite() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(5, 0, 5), 0);
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(7, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert_eq!(level(&w, &s, 6, 0, 5), 8);
    w.set_block(BlockPos::new(5, 0, 5), AIR);
    sim.notify(&w, &s.reg, BlockPos::new(5, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert_eq!(level(&w, &s, 6, 0, 5), 8, "中间的新源不会消失");
    let (mut w, mut sim) = (world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.lava, BlockPos::new(5, 0, 5), 0);
    put(&mut w, &mut sim, &s, s.lava, BlockPos::new(7, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert_eq!(level(&w, &s, 6, 0, 5), 4);
}

#[test]
fn lava_is_slower_and_reaches_only_four_blocks() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.lava, BlockPos::new(5, 0, 5), 0);
    for t in 0..19 {
        sim.step(&mut w, &s.reg, t, usize::MAX);
    }
    assert_eq!(level(&w, &s, 6, 0, 5), 0, "岩浆每 20 刻才更新一次");
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert_eq!(level(&w, &s, 9, 0, 5), 1);
    assert_eq!(level(&w, &s, 10, 0, 5), 0);
}

#[test]
fn lava_meets_water_and_hardens() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.lava, BlockPos::new(5, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(6, 0, 5), 1000);
    for t in 1000..2000 {
        sim.step(&mut w, &s.reg, t, usize::MAX);
    }
    assert_eq!(w.block_or_air(BlockPos::new(5, 0, 5)), OBSIDIAN);
    assert!(snapshot(&w).contains(&COBBLE));
}

#[test]
fn queries_report_heights_and_flow() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(5, 3, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    let src = BlockPos::new(5, 3, 5);
    assert_eq!(surface_y(&w, &s.reg, src), Some(3.0 + SOURCE_HEIGHT));
    assert_eq!(
        surface_y(&w, &s.reg, BlockPos::new(5, 2, 5)),
        Some(3.0),
        "上方有水时填满"
    );
    assert!(submerged_in(&w, &s.reg, [5.5, 3.5, 5.5]).is_some());
    assert!(submerged_in(&w, &s.reg, [5.5, 3.95, 5.5]).is_none());
    let (mut w, mut sim) = (world(), FluidSim::new());
    put(&mut w, &mut sim, &s, s.water, BlockPos::new(5, 0, 5), 0);
    settle(&mut w, &mut sim, &s, usize::MAX);
    let v = flow_vector(&w, &s.reg, BlockPos::new(6, 0, 5));
    assert!(v[0] > 0.0 && v[1] == 0.0);
}

#[test]
fn a_still_sea_is_not_queued_but_a_gap_at_its_edge_is() {
    let (s, mut w, mut sim) = (setup(), world(), FluidSim::new());
    let water = s.reg.fluid_block(s.water, 8).unwrap();
    let stone = s.reg.lookup("base:stone").unwrap();
    for x in 0..16 {
        for z in 0..16 {
            w.set_block(BlockPos::new(x, 2, z), stone);
            w.set_block(BlockPos::new(x, 3, z), water);
        }
    }
    sim.notify_chunk(&w, &s.reg, ChunkPos::new(0, 0, 0), 0);
    // 水面一层都紧邻上方空气，但中间没有一格会变化：只有四周没有岸的一圈会向外流。
    assert!(sim.pending() <= 64, "pending {}", sim.pending());
    settle(&mut w, &mut sim, &s, usize::MAX);
    assert_eq!(level(&w, &s, 8, 3, 8), 8);
    // 水边的空位下面有支撑时会被水填入，载入时就排入。
    let (mut w, mut sim) = (world(), FluidSim::new());
    w.set_block(BlockPos::new(5, 3, 5), water);
    w.set_block(BlockPos::new(5, 2, 5), stone);
    w.set_block(BlockPos::new(6, 2, 5), stone);
    sim.notify_chunk(&w, &s.reg, ChunkPos::new(0, 0, 0), 0);
    assert!(sim.pending() >= 1);
}
