//! 冶炼线端到端：洗选机、尾砂分离机与二、三档熔炉放下、接电、灌料，推进游戏时间后有产出。
//! 期望值由 `ore_recipes` 表里的输入、产出、工时与功率档手算，不取自被测实现的输出。
//! 配方数量比例与工时均为暂定值，见 `mw-content` 的平衡表。

use mw_content::default_items;
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const NOON_MS: u64 = 200_000;

fn blocks() -> Registry {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    reg
}

/// 同档光伏、同档电缆、被测机器依次相邻。电网档位须等于机器档位（低于配方下限、高于端口都不供电）。
/// 光伏满功率：二档 24、三档 96 单位每秒，足够一台冶炼线机器（洗选 20、熔炼 20、分离 40）。
fn place(device: &str, tier: u8, wired: bool) -> (Workshop, BlockPos) {
    let reg = blocks();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(NOON_MS).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, format!("base:solar_panel_t{tier}")),
        (1, format!("base:cable_t{tier}")),
        (2, device.to_owned()),
    ] {
        if wired || x != 1 {
            world.set_block(BlockPos::new(x, 1, 1), reg.lookup(&name).unwrap());
        }
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    (shop, BlockPos::new(2, 1, 1))
}

fn id(key: &str) -> u32 {
    default_items().unwrap().0.id(key).unwrap().0
}

/// 灌 `n` 份 `input`，推进 `ms` 毫秒，返回 (各产出件数, 剩余原料)。
fn run(
    device: &str,
    tier: u8,
    wired: bool,
    input: (&str, u32),
    ms: u64,
    outs: &[&str],
) -> (Vec<u32>, u32) {
    let (mut shop, spot) = place(device, tier, wired);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    let key = id(input.0);
    assert_eq!(
        shop.with_machine(spot, |m| m.insert(key, input.1)),
        Some(input.1)
    );
    shop.advance(ms).unwrap();
    let made = outs
        .iter()
        .map(|o| shop.with_machine(spot, |m| m.output.count(id(o))).unwrap())
        .collect();
    let left = shop.with_machine(spot, |m| m.input.count(key)).unwrap();
    (made, left)
}

#[test]
fn a_washer_splits_crushed_ore_into_powder_and_tailings() {
    // 每批 3 份铁粉出 2 份粉与 1 份尾砂，3000 毫秒。灌 9 份共三批，9 秒，多留 3 秒。
    let got = run(
        "base:washer_t3",
        3,
        true,
        ("iron_dust", 9),
        12_000,
        &["powder_iron", "tailings"],
    );
    assert_eq!(got, (vec![6, 3], 0));
}

#[test]
fn a_washer_without_a_cable_stays_idle() {
    let got = run(
        "base:washer_t2",
        2,
        false,
        ("iron_dust", 6),
        12_000,
        &["powder_iron", "tailings"],
    );
    assert_eq!(got, (vec![0, 0], 6));
}

#[test]
fn a_tier_two_furnace_smelts_ore_into_ingots_and_slag() {
    // 每批 3 份铁矿出 2 份锭与 1 份炉渣，4000 毫秒。灌 6 份共两批，8 秒，多留 2 秒。
    let got = run(
        "base:furnace_t2",
        2,
        true,
        ("iron_ore", 6),
        10_000,
        &["iron_ingot", "slag"],
    );
    assert_eq!(got, (vec![4, 2], 0));
}

#[test]
fn a_tier_three_furnace_runs_the_copper_recipe() {
    let got = run(
        "base:furnace_t3",
        3,
        true,
        ("copper_ore", 3),
        6_000,
        &["copper_ingot", "slag"],
    );
    assert_eq!(got, (vec![2, 1], 0));
}

#[test]
fn a_separator_recovers_dust_from_tailings() {
    // 每批 4 份尾砂补收 1 份铁粉，5000 毫秒。灌 8 份共两批，10 秒，多留 2 秒。
    let got = run(
        "base:separator_t3",
        3,
        true,
        ("tailings", 8),
        12_000,
        &["iron_dust"],
    );
    assert_eq!(got, (vec![2], 0));
}

#[test]
fn washer_tailings_feed_the_separator_without_losing_any() {
    // 洗选 12 份铁粉共四批得 4 份尾砂，取出后交给分离机补收 1 份铁粉：
    // 12 = 8 份粉 + 4 份尾砂；4 份尾砂恰好一批，尾砂不多不少。
    let (mut wash, w) = place("base:washer_t2", 2, true);
    assert_eq!(
        wash.with_machine(w, |m| m.insert(id("iron_dust"), 12)),
        Some(12)
    );
    wash.advance(15_000).unwrap();
    let tail = id("tailings");
    let (powder, tailings) = wash
        .with_machine(w, |m| {
            (m.output.count(id("powder_iron")), m.output.count(tail))
        })
        .unwrap();
    assert_eq!((powder, tailings), (8, 4));
    assert_eq!(powder + tailings, 12, "输入件数 = 主产出 + 副产出");
    let taken = wash
        .with_machine(w, |m| m.output.extract(tail, tailings))
        .unwrap();
    assert_eq!(taken, 4);

    let (mut sep, s) = place("base:separator_t3", 3, true);
    assert_eq!(sep.with_machine(s, |m| m.insert(tail, taken)), Some(4));
    sep.advance(7_000).unwrap();
    let dust = sep
        .with_machine(s, |m| m.output.count(id("iron_dust")))
        .unwrap();
    assert_eq!(dust, 1);
}
