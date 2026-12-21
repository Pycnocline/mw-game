//! 小型动力机走服务端入口（`on_events` + `advance`）：接电网才抽，没电不动。
//! 手摇发电机一转存 100 单位，动力机每包耗 2 单位，转一次够抽几十包，期望值只看有无与守恒。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

const DRIVER: BlockPos = BlockPos::new(1, 2, 1);
const CRANK: BlockPos = BlockPos::new(1, 2, 3);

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

/// 返回 (抽取管源箱, 目标箱) 里的铜粉数，加在途的。
fn run(powered: bool) -> (u32, u32) {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    let mut put = vec![
        (at(0), "base:chest"),
        (at(1), "base:pipe_extractor"),
        (at(2), "base:pipe_t0"),
        (at(3), "base:pipe_t0"),
        (at(4), "base:chest"),
        (DRIVER, "base:small_driver"),
    ];
    if powered {
        put.extend([
            (BlockPos::new(1, 2, 2), "base:cable_t0"),
            (CRANK, "base:hand_crank_t0"),
        ]);
    }
    for (p, name) in put {
        world.set_block(p, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    let mut drops = chests.on_events(&world, &events);
    drops.extend(state.on_events(&world, &events, &mut chests));
    assert!(drops.is_empty());
    let dust = state.industry.items().id("copper_dust").unwrap().0;
    let src = chests.chest_at(&world, at(0)).unwrap();
    assert_eq!(
        src.write().unwrap().give(Stack {
            item: dust,
            count: 40
        }),
        40
    );
    if powered {
        assert!(state.industry.use_block(CRANK));
    }
    for _ in 0..20 {
        state.advance(1000).unwrap();
    }
    let dst = chests.chest_at(&world, at(4)).unwrap();
    let left = src.read().unwrap().count_of(dust);
    let moved = dst.read().unwrap().count_of(dust);
    assert_eq!(
        left + moved + state.industry.pipes().in_transit(),
        40,
        "每批货只归属一处"
    );
    (left, moved)
}

#[test]
fn the_server_path_runs_a_small_driver_on_grid_power() {
    let (_, moved) = run(true);
    assert!(moved > 0, "接电后抽取管要出货");
}

#[test]
fn the_server_path_leaves_an_unpowered_driver_idle() {
    let (left, moved) = run(false);
    assert_eq!((left, moved), (40, 0));
}
