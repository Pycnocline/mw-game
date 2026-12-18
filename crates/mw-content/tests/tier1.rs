use mw_content::Content;
use mw_items::{builtin, ItemRegistry, RecipeRegistry};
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
        reg.register(BlockDef::solid(name, i as u16)).unwrap();
    }
    reg
}

fn setup() -> (ItemRegistry, RecipeRegistry, Registry, Content) {
    let (items, recipes) = builtin().unwrap();
    let blocks = blocks();
    let content = Content::load(&items, &recipes, &blocks).unwrap();
    (items, recipes, blocks, content)
}

#[test]
fn every_first_tier_item_is_reachable_from_raw_resources() {
    let (items, recipes, _, _) = setup();
    let raw = ["log", "cobble", "sand", "coal", "copper_ore", "iron_ore"];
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
        "battery",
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
    assert_eq!(rs.len(), 3);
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
