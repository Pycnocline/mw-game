//! 窑体跨区块边界：读档后区块陆续流入，结构要在最后一块到齐时成形。
use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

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

/// 控制器在 z=0 面上，外壁伸进 z=-1 的区块。
const O: BlockPos = BlockPos::new(6, 4, 0);

fn world(reg: &Registry) -> World {
    let mut w = World::new();
    for cz in [-1, 0] {
        w.insert_chunk(ChunkPos::new(0, 0, cz), Chunk::filled(AIR));
    }
    let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
    for d in mw_mod_structure::kiln_bricks() {
        w.set_block(O.offset(d), id("kiln_brick"));
    }
    w.set_block(O.offset([-1, 0, 0]), id("kiln_port"));
    w.set_block(O, id("kiln_ctrl"));
    w.drain_events();
    w
}

#[test]
fn a_kiln_across_a_chunk_edge_forms_when_the_chunks_flow_in_after_a_reload() {
    let reg = registry();
    for order in [[-1, 0], [0, -1]] {
        let (items, recipes) = mw_content::default_items().unwrap();
        let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let w = world(&reg);
        let mut chests = Containers::new(&reg, 64);
        for cz in order {
            let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, cz))];
            state.on_events(&w, &events, &mut chests);
        }
        assert!(state.structures.formed(O), "区块流入顺序 {order:?}");
    }
}
