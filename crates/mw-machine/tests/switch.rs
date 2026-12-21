//! 线路开关：断开时网络在此处分开，接通后继续输电；开关状态按位置存档。
//!
//! 手算：恒定源每秒 6 单位，一条线上一个电池；开关断开的头 4 秒电池收不到，接通后再 6 秒，
//! 共 6 × 6 = 36 单位 = 36,000 毫单位。一直接通 10 秒为 60,000 毫单位。

use mw_machine::*;
use mw_power::*;
use mw_save::Persist;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn setup() -> (Factory, World, usize, BlockPos) {
    setup_with(1)
}

fn setup_with(bank_tier: u8) -> (Factory, World, usize, BlockPos) {
    let mut reg = Registry::new();
    let src = reg.register(BlockDef::solid("base:src", 1)).unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 2)).unwrap();
    let sw = reg
        .register(BlockDef::solid("base:grid_switch", 3))
        .unwrap();
    let bank = reg.register(BlockDef::solid("base:battery", 4)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    let kind = CableKind {
        rated_tier: 7,
        capacity: 81_000,
    };
    f.cables.register(wire, kind);
    f.cables.register(sw, kind);
    f.cables.register_switch(sw);
    f.power.register_generator(
        src,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 6,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Constant),
        },
    );
    f.power.register_storage(
        bank,
        StorageKind {
            tier: bank_tier,
            width: 1,
            capacity: 100_000_000,
            leak: 0,
            charge: ChargeMode::FreeOnly,
            priority: 2,
        },
    );
    let at = |x| BlockPos::new(x, 1, 1);
    world.set_block(at(0), src);
    world.set_block(at(1), wire);
    world.set_block(at(2), sw);
    world.set_block(at(3), wire);
    world.set_block(at(4), bank);
    let events = world.drain_events();
    f.on_events(&world, &events);
    let store = f.power.store_at(at(4)).unwrap();
    (f, world, store, at(2))
}

#[test]
fn a_closed_switch_passes_power() {
    let (mut f, _, store, _) = setup();
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 60_000);
}

#[test]
fn an_open_switch_splits_the_line_until_it_is_closed() {
    let (mut f, _, store, sw) = setup();
    assert!(f.cables.is_switch_at(sw));
    assert_eq!(f.toggle_switch(sw), Some(true));
    f.tick_to(4_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
    assert_eq!(f.toggle_switch(sw), Some(false));
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 36_000);
    assert_eq!(f.toggle_switch(BlockPos::new(1, 1, 1)), None);
}

#[test]
fn the_open_state_survives_a_save_and_removing_the_block_forgets_it() {
    let (mut f, mut world, store, sw) = setup();
    f.toggle_switch(sw);
    let bytes = LineStatesSave { factory: &mut f }.save_state();
    let (mut g, _, store_g, _) = setup();
    LineStatesSave { factory: &mut g }
        .load_state(&bytes)
        .unwrap();
    assert!(g.cables.switch_open(sw));
    g.tick_to(10_000).unwrap();
    assert_eq!(g.plant.grid().stored(store_g), 0);
    // 拆掉开关再放回：回到接通。
    let block = mw_world::BlockAccess::block(&world, sw).unwrap();
    world.set_block(sw, AIR);
    let events = world.drain_events();
    f.on_events(&world, &events);
    world.set_block(sw, block);
    let events = world.drain_events();
    f.on_events(&world, &events);
    assert!(!f.cables.switch_open(sw));
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 60_000);
}

#[test]
fn a_creative_source_follows_the_tier_set_by_hand_and_the_tier_survives_a_save() {
    // 电池二档、源默认一档：档位对不上，头 4 秒什么都存不进；
    // 把源调到二档后输出为二档口的额定功率 10×3² = 90 单位/秒，再 6 秒 = 540 单位 = 540,000 毫单位。
    let build = || setup_with(2);
    let (mut f, _, store, _) = build();
    let src = BlockPos::new(0, 1, 1);
    assert!(f.power.is_creative_at(src));
    assert_eq!(f.power.creative_tier(src), Some(1));
    f.tick_to(4_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
    assert_eq!(f.set_creative_tier(src, 2), Some(2));
    f.tick_to(10_000).unwrap();
    let store = f.power.store_at(BlockPos::new(4, 1, 1)).unwrap();
    assert_eq!(f.plant.grid().stored(store), 540_000);
    assert_eq!(f.set_creative_tier(BlockPos::new(1, 1, 1), 3), None);
    let bytes = LineStatesSave::new(&mut f).save_state();
    let (mut g, ..) = build();
    LineStatesSave::new(&mut g).load_state(&bytes).unwrap();
    assert_eq!(g.power.creative_tier(src), Some(2));
}
