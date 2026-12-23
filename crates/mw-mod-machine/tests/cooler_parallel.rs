//! 冷却器并行块数（暂定）：二档 1 块、三档 2 块、四档 4 块同时冷却，每块 5000 毫秒、30 毫升冷却液。
//! 期望值由分片冷却器条目（5000 毫秒、30 毫升）与暂定并行数手算，不取自被测实现。

use mw_content::chem_fluid_id;
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};

/// 放一台 `tier` 档冷却器，灌 `hot` 块热铁锭与足量冷却液，返回推进 `secs` 秒后的 (冷却后铁锭, 剩余热锭, 冷却液毫升)。
fn cool(tier: u8, hot: u32, secs: u64) -> (u32, u32, u32) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, format!("base:solar_panel_t{tier}")),
        (1, format!("base:cable_t{tier}")),
        (2, format!("base:cooler_t{tier}")),
    ] {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    let spot = BlockPos::new(2, 1, 1);
    let id = |k: &str| shop.items().id(k).unwrap().0;
    let (hot_id, ingot) = (id("hot_iron_ingot"), id("iron_ingot"));
    let coolant = chem_fluid_id("coolant").unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(coolant, 1000).unwrap();
        m.insert(hot_id, hot);
    })
    .unwrap();
    shop.advance(secs * 1000).unwrap();
    shop.read_machine(spot, |m| {
        let ml = m.tanks_in[0].read().unwrap().amount();
        (m.output.count(ingot), m.input.count(hot_id), ml)
    })
    .unwrap()
}

#[test]
fn tier_two_and_three_coolers_cool_one_and_two_ingots_at_a_time() {
    // 8 块热锭、每块 5 秒、冷却液每块 30 毫升。6 秒后第一轮做完、第二轮刚开工：
    // 成品 = 并行数，在制 = 并行数，剩余热锭 = 8 - 2 x 并行数，冷却液已扣两轮。
    for (tier, parallel) in [(2u8, 1u32), (3, 2)] {
        let (done, left, ml) = cool(tier, 8, 6);
        assert_eq!(done, parallel, "{tier} 档 6 秒后的成品数");
        assert_eq!(left, 8 - 2 * parallel, "{tier} 档剩余热锭");
        assert_eq!(ml, 1000 - 60 * parallel, "{tier} 档冷却液");
    }
}

#[test]
fn a_tier_three_cooler_finishes_eight_ingots_in_four_rounds() {
    // 2 块并行、每块 5 秒：8 块共四轮 20 秒，冷却液 8 x 30 = 240 毫升。
    let (done, left, ml) = cool(3, 8, 21);
    assert_eq!((done, left, ml), (8, 0, 1000 - 240));
}

#[test]
fn the_tier_four_cooler_has_four_stations() {
    // 四档没有对应光伏，只核对工位数：二、三、四档分别为 1、2、4。
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (i, tier) in [2u8, 3, 4].into_iter().enumerate() {
        let name = format!("base:cooler_t{tier}");
        world.set_block(BlockPos::new(i as Coord, 1, 1), reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    let slots: Vec<usize> = (0..3)
        .map(|i| {
            shop.read_machine(BlockPos::new(i, 1, 1), |m| {
                mw_machine::MachineView::slots(m)
            })
            .unwrap()
        })
        .collect();
    assert_eq!(slots, [1, 2, 4]);
}
