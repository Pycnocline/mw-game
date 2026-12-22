//! 组件线与培养控制器（含营养液）：按设计短文档 `single-block-controllers.md` 手算。
//! 组件：手工一件机壳 4 板 2 杆，组件线一批 4 件用 ceil(4×3.6)=15 板、ceil(2×3.6)=8 杆；培养：1 样本加 100 毫升营养液出 2 样本。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const SPOT: BlockPos = BlockPos::new(2, 1, 1);

fn place(device: &str, tier: u8) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    let solar = format!("base:solar_panel_t{tier}");
    let cable = format!("base:cable_t{tier}");
    // 并联三块同档光伏。
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), solar.as_str()),
        (BlockPos::new(1, 1, 1), cable.as_str()),
        (SPOT, device),
        (BlockPos::new(1, 1, 2), solar.as_str()),
        (BlockPos::new(1, 1, 0), solar.as_str()),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    assert!(shop.is_machine(SPOT), "{device} 放下后应登记为机器");
    shop
}

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap().0
}

fn put(shop: &mut Workshop, key: &str, n: u32) {
    let id = item(shop, key);
    shop.with_machine(SPOT, |m| ItemIo::insert(m, id, n))
        .unwrap();
}

fn made(shop: &Workshop, key: &str) -> u32 {
    let id = item(shop, key);
    shop.read_machine(SPOT, |m| m.output.count(id)).unwrap()
}

#[test]
fn a_component_line_makes_four_from_fifteen_plates_and_eight_rods() {
    let mut shop = place("base:component_line_controller_t3", 3);
    // 三档控制器带一至三档：手工一件机壳 4 板 2 杆，一批四件是 ceil(14.4) 板、ceil(7.2) 杆。
    put(&mut shop, "plate_bronze", 15);
    put(&mut shop, "rod_bronze", 7);
    shop.advance(30_000).unwrap();
    assert_eq!(made(&shop, "casing_t1"), 0, "7 根杆不够一批");
    put(&mut shop, "rod_bronze", 1);
    shop.advance(30_000).unwrap();
    assert_eq!(made(&shop, "casing_t1"), 4);
}

#[test]
fn a_culture_controller_doubles_samples_on_nutrient() {
    let mut shop = place("base:culture_controller_t2", 2);
    put(&mut shop, "culture_sample", 1);
    shop.advance(30_000).unwrap();
    assert_eq!(made(&shop, "culture_sample"), 0, "没有营养液不开工");
    let fluid = shop.fluid_id("nutrient").unwrap();
    shop.with_machine(SPOT, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, 100).unwrap();
    })
    .unwrap();
    shop.advance(30_000).unwrap();
    assert_eq!(made(&shop, "culture_sample"), 2);
}

#[test]
fn a_culture_controller_brews_nutrient_from_distilled_water() {
    let mut shop = place("base:culture_controller_t2", 2);
    let water = shop.fluid_id("distilled_water").unwrap();
    let nutrient = shop.fluid_id("nutrient").unwrap();
    let want = shop
        .recipes_at(SPOT)
        .into_iter()
        .find(|r| r.fluids.outputs.iter().any(|f| f.0 == nutrient))
        .expect("培养控制器有营养液配方")
        .id;
    shop.set_recipe_choice(SPOT, Some(want)).unwrap();
    put(&mut shop, "bone_meal", 2);
    shop.with_machine(SPOT, |m| {
        m.tanks_in[0].write().unwrap().fill(water, 100).unwrap();
    })
    .unwrap();
    shop.advance(30_000).unwrap();
    let out = shop
        .read_machine(SPOT, |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap();
    assert_eq!(out, Some((nutrient, 100)));
}
