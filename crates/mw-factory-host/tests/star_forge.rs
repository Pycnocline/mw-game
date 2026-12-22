//! 熔星炉整机：默认方块表能建出蓝图，照蓝图摆齐后经宿主认出成形，拆一格散架。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{star_forge_blueprint, Slot, STAR_FORGE_ID};
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeSet;

const O: BlockPos = BlockPos::new(8, 4, 8);

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    reg
}

#[test]
fn the_whole_forge_forms_and_breaks() {
    let reg = registry();
    let forge = star_forge_blueprint(&reg).expect("默认方块表应含熔星炉的全部方块");
    assert_eq!(forge.id, STAR_FORGE_ID);
    assert!(forge.cells.len() > 100_000, "{}", forge.cells.len());
    let distinct: BTreeSet<[i32; 3]> = forge.cells.iter().map(|c| c.at).collect();
    assert_eq!(distinct.len(), forge.cells.len(), "蓝图里有重复格");

    let lamp = reg.lookup("base:deco_star_lamp").unwrap();
    assert_eq!(reg.def(lamp).unwrap().emission, 14);

    let mut cells = vec![(O, forge.controllers[0])];
    cells.extend(forge.cells.iter().filter_map(|c| match &c.slot {
        Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        } => (!optional).then(|| (O.offset(c.at), allowed[0])),
    }));
    let mut world = World::new();
    for chunk in cells
        .iter()
        .map(|(p, _)| p.chunk())
        .collect::<BTreeSet<_>>()
    {
        world.insert_chunk(chunk, Chunk::filled(AIR));
    }
    world.drain_events();

    let (items, recipes) = mw_content::default_items().unwrap();
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut chests = Containers::new(&reg, 64);
    let mut feed = |state: &mut FactoryState, world: &mut World| {
        let events = world.drain_events();
        state.on_events(world, &events, &mut chests);
    };
    for &(pos, block) in &cells {
        world.set_block(pos, block);
    }
    feed(&mut state, &mut world);
    assert!(state.structures.formed(O));

    let last = cells.last().unwrap().0;
    world.set_block(last, AIR);
    feed(&mut state, &mut world);
    assert!(!state.structures.formed(O));
}
