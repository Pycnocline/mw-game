//! 熔星炉整机：默认方块表能建出蓝图，照蓝图摆齐后经宿主认出成形，拆一格散架。

use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_mod_structure::{star_forge_blueprint, Slot, STAR_FORGE_ID, STAR_FORGE_ROTORS};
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
    // 楼梯塔的台阶由沙盒登记，这里只要名字。
    reg.register(mw_world::BlockDef::solid("base:stone_slab", 0))
        .unwrap();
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
    // 整机十万格以上，成形后才出现的斜环也算在内。
    let turning: usize = STAR_FORGE_ROTORS
        .iter()
        .map(|r| {
            r.cells(&reg)
                .expect("默认方块表应含转动部分的全部方块")
                .len()
        })
        .sum();
    let total = forge.cells.len() + turning;
    assert!(turning > 0 && total > 100_000, "{total}");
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

/// 整机摆好、按顺序装上给定种类的舱并成形。
fn built(bays: &[&str]) -> FactoryState {
    let reg = registry();
    let forge = star_forge_blueprint(&reg).unwrap();
    let mut cells = vec![(O, forge.controllers[0])];
    cells.extend(forge.cells.iter().filter_map(|c| match &c.slot {
        Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        } => (!optional).then(|| (O.offset(c.at), allowed[0])),
    }));
    let slots = mw_mod_structure::star_forge_parts().filter(|&(k, _)| k == "@bay");
    for ((_, a), kind) in slots.zip(bays) {
        let bay = reg.lookup(&format!("base:star_forge_{kind}_bay")).unwrap();
        cells.push((O.offset(a), bay));
    }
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
    let mut state = built(&["smelt"]);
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
    // 只有存档、熔炉所在的区块还没载入时，也知道它是点着的。
    let (reg, (items, recipes)) = (registry(), mw_content::default_items().unwrap());
    let (away, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
    let mut away = away.star_forges;
    away.load(&bytes).unwrap();
    assert!(away.formed().is_empty() && away.was_lit(O));
    assert!(!away.was_lit(O.offset([1, 0, 0])));
    state.star_forges.load(&bytes).unwrap();
    assert_eq!(state.star_forges.reading(O).unwrap(), reading);
}

/// 批次在制时燃料烧光会熄火；只补燃料就能重新点着、接着做完。
#[test]
fn refuelling_resumes_stalled_batches() {
    let mut state = built(&["smelt"]);
    give(&state, "@fuel_port", "star_core_fuel", 100);
    give(&state, "@item_in", "iron_ore", 4);
    run(&mut state, 30);
    let stalled = state.star_forges.reading(O).unwrap();
    assert_eq!((stalled.lit, stalled.running), (false, 4), "{stalled:?}");

    give(&state, "@fuel_port", "star_core_fuel", 500);
    run(&mut state, 30);
    assert_eq!(hot_ingots(&state), 4);
}

fn fluid(state: &FactoryState, key: &str) -> u32 {
    state.industry.shop.fluid_id(key).unwrap()
}

/// 某个出口罐里这种流体的总量。
fn poured(state: &FactoryState, port: &str, key: &str) -> u32 {
    let id = fluid(state, key);
    let m = machine(state, at(port));
    let m = m.read().unwrap();
    m.tanks_out
        .iter()
        .filter_map(|t| t.read().unwrap().contents())
        .filter(|&(f, _)| f == id)
        .map(|(_, ml)| ml)
        .sum()
}

/// 熔融舱直接出熔融金属；等离子舱要燃烧档 3，有原料气时自动升档，做完降回 1。
#[test]
fn molten_and_plasma_bays_fill_the_fluid_ports() {
    let mut state = built(&["molten", "plasma"]);
    give(&state, "@fuel_port", "star_core_fuel", 2000);
    give(&state, "@item_in", "iron_ore", 3);
    let gas = fluid(&state, "hydrogen");
    let port = machine(&state, at("@fluid_in"));
    let filled = port.read().unwrap().tanks_in[0]
        .write()
        .unwrap()
        .fill(gas, 500);
    assert_eq!(filled.ok(), Some(500));
    run(&mut state, 2);
    let busy = state.star_forges.reading(O).unwrap();
    assert_eq!((busy.level, busy.bays, busy.running), (3, 2, 6), "{busy:?}");

    // 存读档后接着做。
    let bytes = state.star_forges.save();
    state.star_forges.load(&bytes).unwrap();
    run(&mut state, 30);
    assert_eq!(poured(&state, "@molten_out", "molten_iron"), 300);
    assert_eq!(poured(&state, "@plasma_out", "hot_plasma"), 500);
    assert_eq!(state.star_forges.reading(O).unwrap().level, 1);
}

/// 料供得少时，吃同一种矿的两个舱轮着拿，不会有一个一直空着。
#[test]
fn bays_take_turns_when_ore_is_scarce() {
    let mut state = built(&["smelt", "molten"]);
    give(&state, "@fuel_port", "star_core_fuel", 2000);
    for _ in 0..4 {
        give(&state, "@item_in", "iron_ore", 2);
        run(&mut state, 12);
    }
    assert_eq!(hot_ingots(&state), 4);
    assert_eq!(poured(&state, "@molten_out", "molten_iron"), 400);
}
