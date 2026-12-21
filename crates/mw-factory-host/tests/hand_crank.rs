//! 手摇发电机：右键转动一次往发电缓冲里加 100 单位，缓冲上限 300 单位；
//! 不是手摇的方块不被认领；能量落在工场里，随域存档读回。期望值手算：100 单位 = 100,000 毫单位。

use mw_factory_host::{FactoryState, Industry};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

const CRANK: BlockPos = BlockPos::new(2, 4, 8);

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

fn world(reg: &Registry) -> (World, Vec<WorldEvent>) {
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(CRANK, reg.lookup("base:hand_crank_t0").unwrap());
    world.set_block(
        CRANK.offset([1, 0, 0]),
        reg.lookup("base:cable_t0").unwrap(),
    );
    let events = world.drain_events();
    (world, events)
}

fn fuel_units(ind: &Industry) -> u64 {
    ind.generator_fuel(CRANK).map_or(0, |f| f.fuel / 1000)
}

#[test]
fn each_turn_adds_a_hundred_units_until_the_buffer_is_full() {
    let reg = registry();
    let mut ind = Industry::new(&reg).unwrap();
    let (world, events) = world(&reg);
    ind.apply(&world, &events);
    assert!(ind.usable(CRANK));
    assert!(!ind.usable(CRANK.offset([1, 0, 0])), "电缆不是手摇");
    assert_eq!(ind.generator_status(CRANK).map(|v| v.max_output), Some(5));
    for turns in 1..=3 {
        assert!(ind.use_block(CRANK));
        assert_eq!(fuel_units(&ind), 100 * turns);
    }
    // 缓冲 300 单位已满，再转没有效果。
    assert!(!ind.use_block(CRANK));
    assert_eq!(fuel_units(&ind), 300);
}

#[test]
fn the_stored_turns_survive_a_save_and_load() {
    let dir = std::env::temp_dir().join(format!("mw-crank-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let (world, events) = world(&reg);
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);
    assert!(state.industry.use_block(CRANK));
    assert!(state.industry.use_block(CRANK));
    let mut store = DirStore::create(&dir, &reg, Default::default()).unwrap();
    store.begin_batch();
    assert!(state.save_domains(&mut store).is_empty());
    store.flush().unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut r, now) = FactoryState::open(&reg, items, &recipes, 1, Some(&mut store)).unwrap();
    r.align(now, &mut store).unwrap();
    let again = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    r.on_events(&world, &again, &mut chests);
    assert_eq!(fuel_units(&r.industry), 200);
    let _ = std::fs::remove_dir_all(&dir);
}
