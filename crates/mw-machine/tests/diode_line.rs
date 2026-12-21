//! 单向阀：默认朝正 x 一侧放行，翻转后反向挡住；翻转状态按位置存档。
//!
//! 手算：恒定源每秒 6 单位，源在 x=0，电池在 x=4，阀在 x=2。默认放行 10 秒 = 60,000 毫单位；
//! 开头翻转挡住 4 秒后翻回，再 6 秒 = 36,000 毫单位。

use mw_machine::*;
use mw_power::*;
use mw_save::Persist;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn setup() -> (Factory, usize, BlockPos) {
    let mut reg = Registry::new();
    let src = reg.register(BlockDef::solid("base:src", 1)).unwrap();
    let wire = reg.register(BlockDef::solid("base:cable", 2)).unwrap();
    let valve = reg.register(BlockDef::solid("base:grid_diode", 3)).unwrap();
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
    f.cables.register_diode(valve);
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
    for (x, b) in [(0, src), (1, wire), (2, valve), (3, wire), (4, bank)] {
        world.set_block(at(x), b);
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    let store = f.power.store_at(at(4)).unwrap();
    (f, store, at(2))
}

#[test]
fn the_valve_passes_power_toward_the_positive_side_by_default() {
    let (mut f, store, valve) = setup();
    assert!(f.cables.is_diode_at(valve));
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 60_000);
}

#[test]
fn a_flipped_valve_blocks_until_it_is_flipped_back() {
    let (mut f, store, valve) = setup();
    assert_eq!(f.flip_diode(valve), Some(true));
    f.tick_to(4_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
    assert_eq!(f.flip_diode(valve), Some(false));
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 36_000);
    assert_eq!(f.flip_diode(BlockPos::new(1, 1, 1)), None);
}

#[test]
fn the_flip_survives_a_save() {
    let (mut f, _, valve) = setup();
    f.flip_diode(valve);
    let bytes = LineStatesSave::new(&mut f).save_state();
    let (mut g, store, _) = setup();
    LineStatesSave::new(&mut g).load_state(&bytes).unwrap();
    assert!(g.cables.diode_flipped(valve));
    g.tick_to(10_000).unwrap();
    assert_eq!(g.plant.grid().stored(store), 0);
}
