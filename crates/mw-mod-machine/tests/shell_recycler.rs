//! 回收机端到端：放下、接二档光伏与电缆，放入成品件后按暂定拆解表出粉与碎粉。
//! 期望值由规则独立推导（四分之一份单位）：齿轮 12 份损耗 2 得 10 份 = 2 份粉 + 2 份碎粉；
//! 板 4 份损耗 1 得 3 份碎粉；杆 2 份无损耗得 2 份碎粉。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn run(part: &str, count: u32, outs: &[&str]) -> Vec<u32> {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, "base:solar_panel_t2"),
        (1, "base:cable_t2"),
        (2, "base:recycler_t2"),
    ] {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot));
    let id = |shop: &Workshop, k: &str| shop.items().id(k).unwrap_or_else(|| panic!("缺 {k}")).0;
    let part = id(&shop, part);
    shop.with_machine(spot, |m| ItemIo::insert(m, part, count))
        .unwrap();
    shop.advance(10_000).unwrap();
    outs.iter()
        .map(|o| {
            let k = id(&shop, o);
            shop.read_machine(spot, |m| m.output.count(k)).unwrap()
        })
        .collect()
}

#[test]
fn a_gear_returns_two_powder_and_two_fines() {
    assert_eq!(
        run("gear_bronze", 1, &["powder_bronze", "fines_bronze"]),
        [2, 2]
    );
}

#[test]
fn a_plate_returns_three_fines_and_a_rod_two() {
    assert_eq!(run("plate_tin", 1, &["fines_tin"]), [3]);
    assert_eq!(run("rod_tin", 1, &["fines_tin"]), [2]);
}
