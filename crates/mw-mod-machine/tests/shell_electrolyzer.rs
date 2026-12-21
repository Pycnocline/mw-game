//! 高档电解槽与抽水机壳端到端：放下、接三档光伏与电缆，灌水后按配方产出。
//! 期望值由规则独立推导：一档电解槽 1000 毫升水得 800 氢与 200 氧（4000 毫秒），
//! 二档是一档的 2 倍，三档是 4 倍，水量、产出与能耗同比放大，时间不变。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

type Tank = Option<(String, u32)>;

fn place(device: &str) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电网档位取首个终端的档位，机器要与电源同档；三档光伏只有 96 单位，带不动四档。
    let tier = device.rsplit('t').next().unwrap();
    for (x, name) in [
        (0, format!("base:solar_panel_t{tier}")),
        (1, format!("base:cable_t{tier}")),
        (2, device.to_owned()),
    ] {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(&name).unwrap());
    }
    // 二档光伏只有 24 单位，二档电解槽要 40：再接一块并联，共 48。
    world.set_block(
        BlockPos::new(1, 1, 2),
        reg.lookup(&format!("base:solar_panel_t{tier}")).unwrap(),
    );
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn tank_out(shop: &Workshop, spot: BlockPos, i: usize) -> Tank {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

fn run(device: &str, water: u32, ms: u64) -> (Tank, Tank) {
    let (mut shop, spot) = place(device);
    let id = shop.fluid_id("water").unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(id, water).unwrap();
    })
    .unwrap();
    shop.advance(ms).unwrap();
    (tank_out(&shop, spot, 0), tank_out(&shop, spot, 1))
}

#[test]
fn tier_two_electrolyzer_splits_double_batches() {
    let (h, o) = run("base:electrolyzer_t2", 2000, 10_000);
    assert_eq!(h, Some(("hydrogen".into(), 1600)));
    assert_eq!(o, Some(("oxygen".into(), 400)));
}

#[test]
fn tier_three_electrolyzer_splits_quadruple_batches() {
    let (h, o) = run("base:electrolyzer_t3", 4000, 10_000);
    assert_eq!(h, Some(("hydrogen".into(), 3200)));
    assert_eq!(o, Some(("oxygen".into(), 800)));
}

#[test]
fn a_partial_batch_waits_for_enough_water() {
    let (h, o) = run("base:electrolyzer_t2", 1999, 10_000);
    assert_eq!((h, o), (None, None));
}

#[test]
fn high_tier_water_pumps_are_machines_with_big_tanks() {
    for (t, ml) in [(2, 8000), (3, 16000), (4, 32000)] {
        let (shop, spot) = place(&format!("base:water_pump_t{t}"));
        let cap = shop
            .read_machine(spot, |m| m.tanks_out[0].read().unwrap().capacity())
            .unwrap();
        assert_eq!(cap, ml, "t{t}");
    }
}
