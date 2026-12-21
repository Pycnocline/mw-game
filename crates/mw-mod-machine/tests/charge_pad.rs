//! 充电垫端到端：空电池放进去，耗电后变成同级满电池。
//! 期望值由规则独立推导（数值暂定）：一档垫只做一级电池，三档垫做一至三级；
//! 一件空电池换一件满电池，不多不少；一次性电池没有空件，不能充。
//! 不比较具体耗时，只在给足时间后核对件数。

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
        (BlockPos::new(1, 2, 1), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 1, 0), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 0, 1), format!("base:solar_panel_t{tier}")),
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

/// 往机器里放 `put`，推进 `ms`，读 `read` 各物品在出料口的数量。
fn run(device: &str, put: &[(&str, u32)], ms: u64, read: &[&str]) -> Vec<u32> {
    let (mut shop, spot) = place(device);
    for (k, n) in put {
        let id = item(&shop, k);
        shop.with_machine(spot, |m| ItemIo::insert(m, id, *n))
            .unwrap();
    }
    shop.advance(ms).unwrap();
    read.iter()
        .map(|k| {
            let id = item(&shop, k);
            shop.read_machine(spot, |m| m.output.count(id)).unwrap()
        })
        .collect()
}

const SETTLE_MS: u64 = 300_000;

#[test]
fn a_charge_pad_turns_one_empty_cell_into_one_full_cell() {
    let got = run(
        "base:charge_pad_t1",
        &[("cell_t1_empty", 1)],
        SETTLE_MS,
        &["cell_t1"],
    );
    assert_eq!(got, [1]);
}

#[test]
fn a_tier_one_pad_leaves_a_second_level_cell_alone() {
    let got = run(
        "base:charge_pad_t1",
        &[("cell_t2_empty", 1)],
        SETTLE_MS,
        &["cell_t2"],
    );
    assert_eq!(got, [0]);
}

#[test]
fn a_tier_three_pad_knows_all_three_levels_and_a_tier_one_pad_only_the_first() {
    let (shop, spot) = place("base:charge_pad_t3");
    assert_eq!(shop.recipes_at(spot).len(), 3);
    let (shop, spot) = place("base:charge_pad_t1");
    assert_eq!(shop.recipes_at(spot).len(), 1);
}
