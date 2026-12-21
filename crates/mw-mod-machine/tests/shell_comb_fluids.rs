//! 二档离心机拆蜂巢：乳白、油润、酒香蜂巢各出 500 毫升流体加 1 份蜂蜡。
//! 期望值由分片登记独立推导：三种蜂巢的离心产物各为 2 个 1/4 份（每 1/4 份 250 毫升，共 500 毫升）加 1 个 1/4 份蜂蜡；
//! 暂定一次 6000 毫秒、能耗 240（每秒 40，二档并联两块光伏共 48 够用）。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};
fn place(device: &str) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电网档位取首个终端的档位，机器要与电源同档；游戏里光伏最高三档，所以四档只在内容测试里核对映射。
    // 二档光伏只有 24 单位，离心机与空分机要 40：再接一块并联，共 48。
    let tier = device.rsplit('t').next().unwrap();
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 1, 1), format!("base:cable_t{tier}")),
        (BlockPos::new(2, 1, 1), device.to_owned()),
        (BlockPos::new(1, 1, 2), format!("base:solar_panel_t{tier}")),
    ] {
        world.set_block(pos, reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items().id(key).unwrap_or_else(|| panic!("缺 {key}")).0
}

fn tank_out(shop: &Workshop, spot: BlockPos, i: usize) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

#[test]
fn a_centrifuge_presses_fluid_out_of_three_late_combs() {
    for (comb, fluid) in [
        ("comb_milk", "fresh_milk"),
        ("comb_oil", "plant_oil"),
        ("comb_ferment", "ethanol"),
    ] {
        let (mut shop, spot) = place("base:centrifuge_t2");
        let id = item(&shop, comb);
        shop.with_machine(spot, |m| ItemIo::insert(m, id, 1))
            .unwrap();
        shop.advance(6_000).unwrap();
        assert_eq!(
            tank_out(&shop, spot, 0),
            Some((fluid.into(), 500)),
            "{comb}"
        );
        let wax = item(&shop, "beeswax");
        assert_eq!(
            shop.read_machine(spot, |m| m.output.count(wax)).unwrap(),
            1,
            "{comb}"
        );
        let left = shop.read_machine(spot, |m| m.input.count(id)).unwrap();
        assert_eq!(left, 0, "{comb}");
    }
}
