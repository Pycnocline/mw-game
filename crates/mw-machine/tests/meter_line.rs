//! 电网计量表：读串在线路里的通过功率，没有计量表的格子读不到，拆掉后消失。
//!
//! 手算：恒定源每秒 6 单位，源在 x=0，计量表在 x=2，电池在 x=4，通过功率就是 6。

use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn setup() -> (Factory, usize, BlockPos) {
    let mut reg = Registry::new();
    let src = reg.register(BlockDef::solid("base:src", 1)).unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 2)).unwrap();
    let meter = reg.register(BlockDef::solid("base:grid_meter", 3)).unwrap();
    let bank = reg.register(BlockDef::solid("base:battery", 4)).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    f.cables.register(
        wire,
        CableKind {
            rated_tier: 7,
            capacity: 81_000,
        },
    );
    f.cables.register(
        meter,
        CableKind {
            rated_tier: 7,
            capacity: 81_000,
        },
    );
    f.cables.register_meter(meter);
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
            tier: 1,
            width: 1,
            capacity: 100_000_000,
            leak: 0,
            charge: ChargeMode::FreeOnly,
            priority: 2,
        },
    );
    let at = |x| BlockPos::new(x, 1, 1);
    for (x, b) in [(0, src), (1, wire), (2, meter), (3, wire), (4, bank)] {
        world.set_block(at(x), b);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let store = f.power.store_at(at(4)).unwrap();
    (f, store, at(2))
}

#[test]
fn the_meter_reads_the_power_passing_through() {
    let (mut f, store, meter) = setup();
    f.tick_to(1_000).unwrap();
    assert_eq!(f.meter_power(meter), Some(6));
    assert_eq!(f.meter_power(BlockPos::new(1, 1, 1)), None);
    assert_eq!(f.plant.grid().stored(store), 6_000);
}
