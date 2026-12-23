//! 二、三档机壳走浇铸、四档走电解镀铝，五至七档在铸造控制器里做：都以低一档机壳作底坯；三档的飞边（黄铜粉）可回炉。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn place(device: &str) -> (Workshop, BlockPos) {
    powered(device, 2)
}

/// 用 `tier` 档光伏和电缆给设备供电。
fn powered(device: &str, tier: u8) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 二档光伏 24 单位，设备要 40：并联两块。
    let (panel, cable) = (
        format!("base:solar_panel_t{tier}"),
        format!("base:cable_t{tier}"),
    );
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), panel.as_str()),
        (BlockPos::new(1, 1, 1), cable.as_str()),
        (BlockPos::new(2, 1, 1), device),
        (BlockPos::new(1, 1, 2), panel.as_str()),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

/// 放好底坯与熔融金属，选中对应配方，返回推进后的产出数量。
fn cast(base: &str, molten: &str, ml: u32, out: &str, also: Option<&str>) {
    let (mut shop, spot) = place("base:caster_t2");
    let fluid = shop.fluid_id(molten).unwrap();
    let item = shop.items().id(out).unwrap().0;
    let base = shop.items().id(base).unwrap().0;
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == item))
        .expect("机壳有浇铸配方")
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap();
        ItemIo::insert(m, base, 1)
    })
    .unwrap();
    shop.advance(10_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.output.count(item)), Some(1));
    if let Some(also) = also {
        let also = shop.items().id(also).unwrap().0;
        assert_eq!(shop.read_machine(spot, |m| m.output.count(also)), Some(1));
    }
}

#[test]
fn a_second_tier_casing_is_cast_onto_a_first_tier_one() {
    cast("casing_t1", "molten_iron", 600, "casing_t2", None);
}

#[test]
fn a_third_tier_casing_leaves_flash_that_melts_back() {
    cast(
        "casing_t2",
        "molten_brass",
        700,
        "casing_t3",
        Some("powder_brass"),
    );
    let (mut shop, spot) = place("base:melter_t2");
    let scrap = shop.items().id("powder_brass").unwrap().0;
    shop.with_machine(spot, |m| ItemIo::insert(m, scrap, 1))
        .unwrap();
    shop.advance(10_000).unwrap();
    let made = shop
        .read_machine(spot, |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap();
    assert_eq!(made.map(|(_, ml)| ml), Some(100));
}

#[test]
fn a_fourth_tier_casing_is_plated_in_an_electrolyzer() {
    let (mut shop, spot) = powered("base:electrolyzer_t3", 3);
    let fluid = shop.fluid_id("molten_aluminum").unwrap();
    let base = shop.items().id("casing_t3").unwrap().0;
    let out = shop.items().id("casing_t4").unwrap().0;
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .expect("机壳有电解配方")
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, 800).unwrap();
        ItemIo::insert(m, base, 1)
    })
    .unwrap();
    shop.advance(30_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.output.count(out)), Some(1));
}

#[test]
fn a_fifth_tier_casing_is_clad_in_titanium_under_nitrogen() {
    let (mut shop, spot) = powered("base:foundry_controller_t3", 3);
    let titanium = shop.fluid_id("molten_titanium").unwrap();
    let nitrogen = shop.fluid_id("nitrogen").unwrap();
    let base = shop.items().id("casing_t4").unwrap().0;
    let out = shop.items().id("casing_t5").unwrap().0;
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .expect("机壳有覆钛配方")
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(titanium, 1000).unwrap();
        m.tanks_in[1].write().unwrap().fill(nitrogen, 2000).unwrap();
        ItemIo::insert(m, base, 1)
    })
    .unwrap();
    shop.advance(30_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.output.count(out)), Some(1));
}

#[test]
fn a_sixth_tier_casing_is_sintered_with_tungsten_powder() {
    let (mut shop, spot) = powered("base:foundry_controller_t3", 3);
    let nitrogen = shop.fluid_id("nitrogen").unwrap();
    let base = shop.items().id("casing_t5").unwrap().0;
    let powder = shop.items().id("powder_tungsten").unwrap().0;
    let out = shop.items().id("casing_t6").unwrap().0;
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .expect("机壳有烧结配方")
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(nitrogen, 2000).unwrap();
        ItemIo::insert(m, base, 1);
        ItemIo::insert(m, powder, 8)
    })
    .unwrap();
    shop.advance(60_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.output.count(out)), Some(1));
}

#[test]
fn a_seventh_tier_casing_is_infused_with_platinum_and_star_particles() {
    let (mut shop, spot) = powered("base:foundry_controller_t3", 3);
    let platinum = shop.fluid_id("molten_platinum").unwrap();
    let base = shop.items().id("casing_t6").unwrap().0;
    let particle = shop.items().id("stellar_particle").unwrap().0;
    let out = shop.items().id("casing_t7").unwrap().0;
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .expect("机壳有浸渗配方")
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(platinum, 800).unwrap();
        ItemIo::insert(m, base, 1);
        ItemIo::insert(m, particle, 4)
    })
    .unwrap();
    shop.advance(60_000).unwrap();
    assert_eq!(shop.read_machine(spot, |m| m.output.count(out)), Some(1));
}
