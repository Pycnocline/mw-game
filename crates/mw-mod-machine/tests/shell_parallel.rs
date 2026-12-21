//! 并行结构控制器：成型族一座覆盖压板、车削、拉丝、成型四种工艺，选矿族一座覆盖破碎、洗选、分离。
//! 期望由设计表独立给出：控制器的配方集合等于各工艺机器配方集合的并集，且选定其中一条配方真的开工。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
use std::collections::BTreeSet;

const SPOT: BlockPos = BlockPos::new(2, 1, 1);

fn place(device: &str) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 二档光伏 24 单位，设备要的更多：并联三块。
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), "base:solar_panel_t2"),
        (BlockPos::new(1, 1, 1), "base:cable_t2"),
        (SPOT, device),
        (BlockPos::new(1, 1, 2), "base:solar_panel_t2"),
        (BlockPos::new(1, 1, 0), "base:solar_panel_t2"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    assert!(shop.is_machine(SPOT), "{device} 放下后应登记为机器");
    shop
}

fn ids(shop: &Workshop) -> BTreeSet<u32> {
    shop.recipes_at(SPOT).into_iter().map(|r| r.id).collect()
}

fn union_of(parts: &[&str]) -> BTreeSet<u32> {
    parts
        .iter()
        .flat_map(|p| ids(&place(&format!("base:{p}"))))
        .collect()
}

#[test]
fn a_forming_controller_covers_four_processes() {
    let want = union_of(&["press_t2", "lathe_t2", "wire_drawer_t2", "former_t2"]);
    assert!(want.len() > 20, "四种工艺的配方不会太少");
    assert_eq!(ids(&place("base:forming_controller_t2")), want);
}

#[test]
fn an_ore_complex_controller_covers_three_processes() {
    let want = union_of(&["crusher_t2", "washer_t2", "separator_t3"]);
    assert_eq!(ids(&place("base:ore_complex_controller_t2")), want);
}

#[test]
fn a_picked_press_recipe_runs_in_the_forming_controller() {
    let mut shop = place("base:forming_controller_t2");
    let ingot = shop.items().id("iron_ingot").unwrap().0;
    let press = place("base:press_t2");
    let recipe = press
        .recipes_at(SPOT)
        .into_iter()
        .find(|r| r.inputs.len() == 1 && r.inputs[0].0 == ingot)
        .expect("压板有铁锭配方");
    let (out_item, out_n) = recipe.outputs[0];
    shop.set_recipe_choice(SPOT, Some(recipe.id)).unwrap();
    let need = recipe.inputs[0].1;
    shop.with_machine(SPOT, |m| ItemIo::insert(m, ingot, need))
        .unwrap();
    shop.advance(30_000).unwrap();
    assert_eq!(
        shop.read_machine(SPOT, |m| m.output.count(out_item))
            .unwrap(),
        out_n
    );
}
