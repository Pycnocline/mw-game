//! 二到七档控制板各走自己的湿法或熔融工序，都以低一档控制板作底板。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

/// 一台由两块同档光伏供电的设备。
fn powered(device: &str, tier: u8) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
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
    (shop, BlockPos::new(2, 1, 1))
}

/// 放好底板、配料和液体，选中做 `tier` 档控制板的配方，推进后应出一块。
fn make(tier: u8, device: &str, parts: &[(&str, u32)], fluid: (&str, u32)) {
    let power = if device.ends_with("t2") { 2 } else { 3 };
    let (mut shop, spot) = powered(device, power);
    let id = |k: &str| shop.items().id(k).unwrap().0;
    let base = id(&format!("control_board_t{}", tier - 1));
    let out = id(&format!("control_board_t{tier}"));
    let parts: Vec<_> = parts.iter().map(|&(k, n)| (id(k), n)).collect();
    let liquid = shop.fluid_id(fluid.0).unwrap();
    let want = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.outputs.first().is_some_and(|o| o.0 == out))
        .unwrap_or_else(|| panic!("{device} 没有 {tier} 档控制板配方"))
        .id;
    shop.set_recipe_choice(spot, Some(want)).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0]
            .write()
            .unwrap()
            .fill(liquid, fluid.1)
            .unwrap();
        ItemIo::insert(m, base, 1);
        for &(item, n) in &parts {
            ItemIo::insert(m, item, n);
        }
    })
    .unwrap();
    shop.advance(60_000).unwrap();
    let made = shop.read_machine(spot, |m| m.output.count(out));
    assert_eq!(made, Some(1), "{tier} 档");
}

#[test]
fn each_board_tier_has_its_own_process() {
    let caster = "base:caster_t2";
    let cell = "base:electrolyzer_t3";
    let foundry = "base:foundry_controller_t3";
    make(
        2,
        caster,
        &[("iron_plate", 1), ("wire", 2)],
        ("molten_tin", 100),
    );
    make(3, cell, &[("plate_brass", 1), ("wire", 4)], ("water", 1000));
    make(
        4,
        caster,
        &[("plate_aluminum", 1), ("wire", 4)],
        ("molten_aluminum", 200),
    );
    make(5, foundry, &[("plate_titanium", 1)], ("molten_nickel", 100));
    make(
        6,
        foundry,
        &[("plate_tungsten", 1), ("powder_tungsten", 2)],
        ("nitrogen", 1000),
    );
    make(
        7,
        foundry,
        &[("wire_platinum", 8)],
        ("molten_platinum", 200),
    );
}
