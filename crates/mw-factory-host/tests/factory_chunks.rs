//! 工厂占用的区块：含机器、电缆、管线、箱子或储罐的区块算，纯地形不算。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg.register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    reg
}

#[test]
fn only_chunks_with_factory_blocks_are_reported() {
    let reg = registry();
    let (items, recipes) = mw_content::default_items().unwrap();
    let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let chests = Containers::new(&reg, 64);
    let mut world = World::new();
    // 每块一个方块：机器、管线标签格、箱子、储罐，另有纯石头和空区块。
    let kinds = [
        ("base:crusher", true),
        ("base:cable", true),
        ("base:pipe_t0", true),
        ("base:chest", true),
        ("base:tank", true),
        ("base:stone", false),
    ];
    for (i, (name, _)) in kinds.iter().enumerate() {
        let mut chunk = Chunk::filled(AIR);
        chunk.set(BlockPos::new(1, 1, 1).local(), reg.lookup(name).unwrap());
        world.insert_chunk(ChunkPos::new(i as i32, 0, 0), chunk);
    }
    world.insert_chunk(ChunkPos::new(9, 0, 0), Chunk::filled(AIR));
    let found = state.factory_chunks(&world, &|id| chests.is_container_block(id));
    let want: Vec<_> = kinds
        .iter()
        .enumerate()
        .filter(|(_, (_, hit))| *hit)
        .map(|(i, _)| ChunkPos::new(i as i32, 0, 0))
        .collect();
    assert_eq!(found.into_iter().collect::<Vec<_>>(), want);
}
