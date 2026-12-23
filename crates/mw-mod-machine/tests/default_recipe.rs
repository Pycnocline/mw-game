//! 默认配方：放什么料就按该料的默认配方加工，不用先选；手动选中后锁定。
use mw_machine::{register_machine_blocks, Block, ItemIo, MachineView, Status};
use mw_mod_machine::Workshop;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn at(x: i32) -> BlockPos {
    BlockPos::new(coord(mw_world::CHUNK_SIZE - 2 + x), 0, 0)
}

fn powered(device: &str) -> (Workshop, World) {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    world.insert_chunk(at(0).chunk(), Chunk::filled(AIR));
    world.insert_chunk(at(2).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [(0, "base:generator"), (1, "base:cable"), (2, device)] {
        world.set_block(at(x), blocks.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(0), coal, 50), 50);
    (shop, world)
}

fn id(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap().0
}

fn feed(shop: &mut Workshop, key: &str, n: u32) {
    let i = id(shop, key);
    assert_eq!(shop.with_machine(at(2), |m| m.insert(i, n)), Some(n));
}

fn out_count(shop: &Workshop, key: &str) -> u32 {
    let i = id(shop, key);
    shop.read_machine(at(2), |m| m.output.count(i)).unwrap()
}

#[test]
fn crusher_turns_an_ingot_into_dust_without_choosing() {
    let (mut shop, _) = powered("base:crusher");
    feed(&mut shop, "iron_ingot", 2);
    shop.advance(20_000).unwrap();
    assert_eq!(out_count(&shop, "iron_dust"), 2);
}

#[test]
fn default_recipe_of_a_shared_input_is_gear_and_tube_needs_a_pick() {
    let (mut shop, _) = powered("base:former_t1");
    let ingot = id(&shop, "iron_ingot");
    let default = shop.default_recipe_at(at(2), ingot).unwrap();
    let rows = shop.recipes_at(at(2));
    let names: std::collections::BTreeMap<u32, String> = rows
        .iter()
        .map(|r| {
            (
                r.id,
                shop.items()
                    .get(mw_items::ItemId(r.outputs[0].0))
                    .key
                    .clone(),
            )
        })
        .collect();
    let out = |rid: u32| names[&rid].clone();
    assert!(out(default).starts_with("gear"));
    // 两块锭够做管但不够做齿轮：默认配方挡住了同料的其余配方，机器等料而不是改做管。
    feed(&mut shop, "iron_ingot", 2);
    shop.advance(30_000).unwrap();
    assert_eq!(out_count(&shop, "iron_tube"), 0);
    // 手动选中管后锁定，按所选配方做。
    let tube = rows
        .iter()
        .find(|r| r.inputs.first().map(|i| i.0) == Some(ingot) && out(r.id) == "iron_tube")
        .unwrap()
        .id;
    shop.set_recipe_choice(at(2), Some(tube)).unwrap();
    shop.advance(30_000).unwrap();
    assert_eq!(out_count(&shop, "iron_tube"), 1);
}

#[test]
fn a_full_output_stops_the_machine_and_says_why() {
    let (mut shop, _) = powered("base:crusher");
    feed(&mut shop, "iron_ingot", 64);
    shop.advance(600_000).unwrap();
    let dust = id(&shop, "iron_dust");
    assert_eq!(out_count(&shop, "iron_dust"), 64);
    feed(&mut shop, "iron_ingot", 10);
    shop.advance(60_000).unwrap();
    assert_eq!(out_count(&shop, "iron_dust"), 64);
    let status = shop.read_machine(at(2), |m| m.status()).unwrap();
    assert_eq!(status, Status::Idle(Block::OutputFull(dust)));
}
