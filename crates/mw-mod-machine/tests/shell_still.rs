//! 小型蒸馏釜的蒸馏水：每 1000 毫升水蒸出 900 毫升蒸馏水，4000 毫秒一批，蒸发的 100 毫升不入罐。
//! 温水已经热了，同样 1000 毫升得 900 毫升，2000 毫秒一批，用电 20，冷水要 80，所以每秒 10 单位比 20。
//! 期望值取自分片 `industry-chemistry-later`（1000 毫升水得 900 毫升，蒸发 100 毫升单列）。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

#[test]
fn a_still_turns_each_thousand_millilitres_of_water_into_nine_hundred() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), "base:solar_panel_t1"),
        (BlockPos::new(1, 1, 1), "base:cable_t1"),
        (BlockPos::new(2, 1, 1), "base:still_t1"),
        (BlockPos::new(1, 1, 2), "base:solar_panel_t1"),
        (BlockPos::new(1, 1, 0), "base:solar_panel_t1"),
        (BlockPos::new(1, 2, 1), "base:solar_panel_t1"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot));
    let water = shop.fluid_id("water").unwrap();
    shop.read_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(water, 2000).unwrap();
    })
    .unwrap();
    shop.advance(9_000).unwrap();
    let got = shop
        .read_machine(spot, |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap()
        .map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a));
    // 两整批：9000 毫秒够 2 批（各 4000），得 1800 毫升。
    assert_eq!(got, Some(("distilled_water".to_owned(), 1800)));
}

#[test]
fn warm_water_distils_in_half_the_time_for_a_quarter_of_the_energy() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    let spot = BlockPos::new(2, 1, 1);
    world.insert_chunk(spot.chunk(), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(spot, reg.lookup("base:still_t1").unwrap());
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let fluid = |key| shop.fluid_id(key).unwrap();
    let plan = |from: u32| {
        let recipes = shop.recipes_at(spot);
        let mut found = recipes.iter().filter(|r| {
            r.fluids.inputs == [(from, 1000)]
                && r.fluids.outputs == [(fluid("distilled_water"), 900)]
        });
        found
            .next()
            .map(|r| (r.modes[0].duration_ms, r.modes[0].power))
    };
    assert_eq!(plan(fluid("water")), Some((4_000, 20)));
    assert_eq!(plan(fluid("warm_water")), Some((2_000, 10)));
}
