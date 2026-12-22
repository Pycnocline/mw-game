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

fn at(key: &str) -> BlockPos {
    let mut parts = mw_mod_structure::star_forge_parts().filter(|&(k, _)| k == key);
    O.offset(parts.next().expect("蓝图里应有这个部件").1)
}

fn machine(
    state: &FactoryState,
    pos: BlockPos,
) -> std::sync::Arc<std::sync::RwLock<mw_machine::Machine>> {
    let f = &state.industry.shop.factory;
    let id = f.machines.machine_at(pos).expect("口应是机器");
    f.plant
        .machine_handle(id)
        .and_then(|m| m.upgrade())
        .unwrap()
}

fn item(state: &FactoryState, key: &str) -> u32 {
    state.industry.items().id(key).unwrap().0
}

fn give(state: &FactoryState, port: &str, key: &str, n: u32) {
    let id = item(state, key);
    let m = machine(state, at(port));
    assert_eq!(m.write().unwrap().input.insert(id, n), n);
}

fn hot_ingots(state: &FactoryState) -> u32 {
    let hot = item(state, "hot_iron_ingot");
    let out = machine(state, at("@hot_out"));
    let m = out.read().unwrap();
    let got = m.output.items();
    got.into_iter()
        .filter(|&(i, _)| i == hot)
        .map(|(_, n)| n)
        .sum()
}

/// 整机摆好、装一个熔炼舱并成形。
fn built() -> FactoryState {
    let reg = registry();
    let forge = star_forge_blueprint(&reg).unwrap();
    let mut cells = vec![(O, forge.controllers[0])];
    cells.extend(forge.cells.iter().filter_map(|c| match &c.slot {
        Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        } => (!optional).then(|| (O.offset(c.at), allowed[0])),
    }));
    let bay = reg.lookup("base:star_forge_smelt_bay").unwrap();
    cells.push((at("@bay"), bay));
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
    for &(pos, block) in &cells {
        world.set_block(pos, block);
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);

    state
}

fn run(state: &mut FactoryState, seconds: u32) {
    for _ in 0..seconds {
        state.advance(1000).unwrap();
    }
}

/// 整机摆好后：燃料口放燃料、入料口放矿，熔炼舱并行四批，十秒后热锭出口有货，读档接着走。
#[test]
fn fuel_and_ore_become_hot_ingots() {
    let mut state = built();
    give(&state, "@fuel_port", "star_core_fuel", 500);
    give(&state, "@item_in", "iron_ore", 6);
    run(&mut state, 30);
    let reading = state.star_forges.reading(O).unwrap();
    assert_eq!(
        (hot_ingots(&state), reading.bays, reading.batches),
        (6, 1, 6),
        "{reading:?}"
    );
    assert!(reading.lit);

    let bytes = state.star_forges.save();
    state.star_forges.load(&bytes).unwrap();
    assert_eq!(state.star_forges.reading(O).unwrap(), reading);
}

/// 批次在制时燃料烧光会熄火；只补燃料就能重新点着、接着做完。
#[test]
fn refuelling_resumes_stalled_batches() {
    let mut state = built();
    give(&state, "@fuel_port", "star_core_fuel", 100);
    give(&state, "@item_in", "iron_ore", 4);
    run(&mut state, 30);
    let stalled = state.star_forges.reading(O).unwrap();
    assert_eq!((stalled.lit, stalled.running), (false, 4), "{stalled:?}");

    give(&state, "@fuel_port", "star_core_fuel", 500);
    run(&mut state, 30);
    assert_eq!(hot_ingots(&state), 4);
}
