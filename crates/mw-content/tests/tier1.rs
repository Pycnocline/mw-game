use mw_content::default_items;
use mw_content::Content;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::*;
use mw_power::*;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeSet;

fn blocks() -> Registry {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/packs/default/blocks.json"
    ))
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut reg = Registry::new();
    for (i, name) in v["blocks"].as_object().unwrap().keys().enumerate() {
        reg.register(BlockDef::solid(name, i as u32)).unwrap();
    }
    reg
}

fn setup() -> (ItemRegistry, RecipeRegistry, Registry, Content) {
    let (items, recipes) = default_items().unwrap();
    let blocks = blocks();
    let content = Content::load(&items, &recipes, &blocks).unwrap();
    (items, recipes, blocks, content)
}

#[test]
fn every_first_tier_item_is_reachable_from_raw_resources() {
    let (items, recipes, _, _) = setup();
    let raw = [
        "log",
        "cobble",
        "sand",
        "coal",
        "copper_ore",
        "iron_ore",
        "zinc_ore",
    ];
    let mut have: BTreeSet<_> = raw.iter().map(|k| items.id(k).unwrap()).collect();
    loop {
        let before = have.len();
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || items.id(&r.station).is_some_and(|s| have.contains(&s));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if have.len() == before {
            break;
        }
    }
    // Items other threads add (fibre, leather) have their own raw sources.
    let tier1 = [
        "stone",
        "glass",
        "copper_ingot",
        "iron_ingot",
        "gear",
        "wire",
        "circuit",
        "furnace",
        "press",
        "generator",
        "charcoal",
        "copper_dust",
        "iron_dust",
        "copper_plate",
        "iron_plate",
        "cable",
        "crusher",
        "iron_rod",
        "copper_rod",
        "iron_tube",
        "lathe_t1",
        "wire_drawer_t1",
        "former_t1",
    ];
    let missing: Vec<_> = tier1
        .iter()
        .filter(|k| !have.contains(&items.id(k).unwrap()))
        .collect();
    assert!(missing.is_empty(), "unreachable: {missing:?}");
}

#[test]
fn machine_recipes_have_whole_power() {
    let (items, _, blocks, content) = setup();
    let crusher = blocks.lookup("base:crusher").unwrap();
    let rs = content.recipes_for(crusher);
    // 手写 3 条，另有 140 条分片暂定配方（编号前缀 shardm_），
    // 以及原料来源的 5 条（煤、硫矿、石英、树脂藤、钨锭出粉）。
    assert_eq!(rs.len(), 3 + 140 + 5);
    assert!(rs.iter().all(|r| r.modes[0].power == 20));
    let copper = items.id("copper_ore").unwrap().0;
    let r = rs.iter().find(|r| r.inputs == [(copper, 2)]).unwrap();
    assert_eq!((r.modes[0].duration_ms, r.modes[0].power), (4000, 20));
    let press = content.recipes_for(blocks.lookup("base:press").unwrap());
    assert!(
        press.iter().all(|r| r.modes[0].power == 20),
        "tier 1 machines draw 20 units/s"
    );
}

/// A coal-fired generator runs a crusher: 2 copper ore become 3 copper dust.
#[test]
fn coal_runs_a_crusher_end_to_end() {
    let (items, _, blocks, content) = setup();
    let id = |n| blocks.lookup(n).unwrap();
    let key = |k: &str| items.id(k).unwrap().0;
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let plant = Plant::new(Grid::new(GridSpec::default()), Box::new(GreedyAllocator));
    let mut f = Factory::new(plant);
    content.install(&mut f);
    let at = |x| BlockPos::new(x, 0, 0);
    for (x, b) in [
        (0, "base:generator"),
        (1, "base:cable"),
        (2, "base:cable"),
        (3, "base:crusher"),
    ] {
        world.set_block(at(x), id(b));
    }
    let events = world.drain_events();
    f.on_events(&world, &events);
    assert_eq!(
        f.power
            .insert_fuel(f.plant.grid_mut(), at(0), key("coal"), 1),
        1
    );
    let crusher = f.machines.machine_at(at(3)).unwrap();
    let recipe = content
        .recipes_for(id("base:crusher"))
        .iter()
        .find(|r| r.inputs[0].0 == key("copper_ore"))
        .unwrap();
    f.plant.machine_mut(crusher).insert(key("copper_ore"), 2);
    f.plant
        .machine_mut(crusher)
        .set_order(recipe.clone(), 1, 0)
        .unwrap();
    f.tick_to(4000).unwrap();
    assert_eq!(f.plant.machine(crusher).output.count(key("copper_dust")), 3);
    // 20 units/s for 4 s is 80 units out of the coal's 600.
    let src = f.power.source_at(at(0)).unwrap();
    assert_eq!(f.plant.grid().fuel(src), 520_000);
}

#[test]
fn fuel_values_follow_the_design_table() {
    let (items, _, blocks, content) = setup();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    content.install(&mut f);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(
        BlockPos::new(0, 0, 0),
        blocks.lookup("base:generator").unwrap(),
    );
    let events = world.drain_events();
    f.on_events(&world, &events);
    let pos = BlockPos::new(0, 0, 0);
    let src = f.power.source_at(pos).unwrap();
    // Heat 1000 per coal at 60 percent, 300 per log at 60 percent.
    f.power
        .insert_fuel(f.plant.grid_mut(), pos, items.id("coal").unwrap().0, 2);
    f.power
        .insert_fuel(f.plant.grid_mut(), pos, items.id("log").unwrap().0, 5);
    assert_eq!(f.plant.grid().fuel(src), (2 * 600 + 5 * 180) * 1000);
    // The tank holds 64 coal and no more.
    assert_eq!(
        f.power
            .insert_fuel(f.plant.grid_mut(), pos, items.id("coal").unwrap().0, 100),
        62 - 2
    );
}

#[test]
fn lathe_and_wire_drawer_turn_one_ingot_into_two_wires() {
    let (items, _, blocks, content) = setup();
    let id = |n| blocks.lookup(n).unwrap();
    let key = |k: &str| items.id(k).unwrap().0;
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(GreedyAllocator),
    ));
    content.install(&mut f);
    // A cable run along x with the two machines sitting on top of it.
    let at = |x| BlockPos::new(x, 1, 0);
    for x in 1..=4 {
        world.set_block(BlockPos::new(x, 0, 0), id("base:cable"));
    }
    world.set_block(BlockPos::new(0, 0, 0), id("base:generator"));
    world.set_block(at(2), id("base:lathe_t1"));
    world.set_block(at(4), id("base:wire_drawer_t1"));
    let events = world.drain_events();
    f.on_events(&world, &events);
    f.power
        .insert_fuel(f.plant.grid_mut(), BlockPos::new(0, 0, 0), key("coal"), 1);
    let run = |f: &mut Factory, x: i32, input: &str, n: u64, until: u64| {
        let machine = f.machines.machine_at(at(x)).unwrap();
        let block = world_block(x);
        let recipe = content
            .recipes_for(id(block))
            .iter()
            .find(|r| r.inputs[0].0 == key(input))
            .unwrap();
        f.plant
            .machine_mut(machine)
            .set_order(recipe.clone(), n, 0)
            .unwrap();
        f.tick_to(until).unwrap();
        machine
    };
    fn world_block(x: i32) -> &'static str {
        if x == 2 {
            "base:lathe_t1"
        } else {
            "base:wire_drawer_t1"
        }
    }
    let lathe = f.machines.machine_at(at(2)).unwrap();
    f.plant.machine_mut(lathe).insert(key("copper_ingot"), 1);
    run(&mut f, 2, "copper_ingot", 1, 2000);
    assert_eq!(f.plant.machine(lathe).output.count(key("copper_rod")), 2);
    // Hand the rods over, as a belt would.
    let rods = f
        .plant
        .machine_mut(lathe)
        .output
        .extract(key("copper_rod"), 2);
    let drawer = f.machines.machine_at(at(4)).unwrap();
    f.plant.machine_mut(drawer).insert(key("copper_rod"), rods);
    run(&mut f, 4, "copper_rod", 2, 4000);
    assert_eq!(f.plant.machine(drawer).output.count(key("wire")), 2);
}

#[test]
fn the_assembler_makes_circuits_and_the_machines_that_use_them() {
    let (items, _, blocks, content) = setup();
    let asm = blocks.lookup("base:assembler").unwrap();
    let rs = content.recipes_for(asm);
    // 旧表 20 条，另有 191 个机器壳放置物品的暂定装配机配方：225 个壳减去 40 台工作台升级
    // （40 = 原 30 台加冶炼线 8 台，再加冷却器 3 至 4 档 2 台），再加洁净车间的 6 个壳。
    // 手摇发电机是零档壳，没有上一档，也走装配机，再加 1。
    // 后期分组的 145 个新壳（147 减去已在旧表的 2 个）也走装配机。
    // 其中合金炉 2 至 5 档 4 台走工作台升级，所以减 4；混合机与离心机 3 至 4 档 4 台同样走工作台升级，再减 4。
    // 创造电源、天然矿石和炼钢中间态不给配方，再减 8。
    // 四种组件七档各一条装配机配方（二至四档机壳改走流体配方，少 3 条），再加首件菌种样本 1 条。
    assert_eq!(
        // 六档机壳改走流体配方，装配机少一条；记在左边，免得和总数那几行撞车。
        rs.len() + 1,
        // 厂房化：28 个厂房方块走装配机，4 个旧微型洁净舱控制器移除。
        // 最后 +4：池式大堆芯的控制器与格架、整机汽轮机组与乏燃料水池的控制器。再 +2：联动件、新燃料棒。再 -3：水车和风车改在工作台做。
        // 芯片工序的 15 个方块；五至七档用成品芯片装控制板各 1 条，共 3 条。再 +1：五档压板机由装配机装出。
        6 + 7 + 7 + 185 + 6 + 1 + 145 - 4 - 3 - 4 - 8 + 4 * 7 - 4 + 1 + 28 + 15 - 4 + 4 + 2 - 3
            + 3
            + 1
    );
    let circuit = items.id("circuit").unwrap();
    let r = rs
        .iter()
        .find(|r| r.outputs == vec![(circuit.0, 2)])
        .unwrap();
    assert_eq!(r.modes[0].duration_ms, 3000);
    // 2 circuits from one batch beat the hand recipe's 1.
    assert!(rs.iter().all(|r| r.min_tier <= 1));
}
