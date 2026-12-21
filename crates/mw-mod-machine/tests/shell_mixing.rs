//! 混合机、离心机与空分机壳端到端：放下、接二档光伏与电缆，投料或空转后按暂定配方产出。
//! 期望值由规则独立推导（分片只给“按声明比例整批混合、原量拆回、输出口满则停”，比例与量为暂定）：
//! 玻璃配料 = 3 份石英粉加 1 份黏土粉得 4 份；硅还原混料 = 石英粉与碳粉各 1 份得 2 份；
//! 硫煤混粉 = 硫粉与煤粉各 1 份得 2 份。离心机按同一比例把整批拆回。
//! 空分机一批 4000 毫秒出 780 毫升氮与 210 毫升氧（空气约 78 比 21，二档），氮罐 4000、氧罐 2000 毫升。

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

#[test]
fn mixers_blend_by_the_declared_ratio_on_tiers_two_and_three() {
    for t in 2..=3 {
        let dev = format!("base:mixer_t{t}");
        let glass = run(
            &dev,
            &[("powder_quartz", 3), ("powder_clay", 1)],
            5_000,
            &["mix_glass_batch"],
        );
        assert_eq!(glass, [4], "t{t}");
        let si = run(
            &dev,
            &[("powder_quartz", 1), ("powder_carbon", 1)],
            5_000,
            &["mix_silicon_charge"],
        );
        assert_eq!(si, [2], "t{t}");
        let coal = run(
            &dev,
            &[("powder_sulfur", 1), ("powder_coal", 1)],
            5_000,
            &["mix_sulfur_coal"],
        );
        assert_eq!(coal, [2], "t{t}");
    }
}

#[test]
fn a_mixer_waits_for_a_whole_ratio() {
    // 只有 2 份石英粉、1 份黏土粉，不够 3 比 1 的一整批，什么也不出。
    let out = run(
        "base:mixer_t2",
        &[("powder_quartz", 2), ("powder_clay", 1)],
        10_000,
        &["mix_glass_batch"],
    );
    assert_eq!(out, [0]);
}

#[test]
fn centrifuges_give_back_exactly_what_went_in() {
    for t in 2..=3 {
        let dev = format!("base:centrifuge_t{t}");
        let glass = run(
            &dev,
            &[("mix_glass_batch", 4)],
            6_000,
            &["powder_quartz", "powder_clay"],
        );
        assert_eq!(glass, [3, 1], "t{t}");
        let si = run(
            &dev,
            &[("mix_silicon_charge", 2)],
            6_000,
            &["powder_quartz", "powder_carbon"],
        );
        assert_eq!(si, [1, 1], "t{t}");
        let coal = run(
            &dev,
            &[("mix_sulfur_coal", 2)],
            6_000,
            &["powder_sulfur", "powder_coal"],
        );
        assert_eq!(coal, [1, 1], "t{t}");
    }
}

fn tank_out(shop: &Workshop, spot: BlockPos, i: usize) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

#[test]
fn an_air_separator_makes_nitrogen_and_oxygen_without_any_input() {
    let (mut shop, spot) = place("base:air_separator_t2");
    shop.advance(5_000).unwrap();
    assert_eq!(tank_out(&shop, spot, 0), Some(("nitrogen".into(), 780)));
    assert_eq!(tank_out(&shop, spot, 1), Some(("oxygen".into(), 210)));
}

#[test]
fn an_air_separator_stops_when_an_output_cannot_take_a_whole_batch() {
    let (mut shop, spot) = place("base:air_separator_t2");
    // 一分钟可跑 15 批，但氮罐 4000 毫升只放得下 5 批（3900），氧罐 2000 毫升可放 9 批：
    // 氮先满，整台停；氧只出了 5 批，1050 毫升，不拆批也不丢。
    shop.advance(60_000).unwrap();
    assert_eq!(tank_out(&shop, spot, 0), Some(("nitrogen".into(), 3900)));
    assert_eq!(tank_out(&shop, spot, 1), Some(("oxygen".into(), 1050)));
}

#[test]
fn tier_three_air_separator_doubles_its_tanks() {
    let (shop, spot) = place("base:air_separator_t3");
    let caps = shop
        .read_machine(spot, |m| {
            (
                m.tanks_out[0].read().unwrap().capacity(),
                m.tanks_out[1].read().unwrap().capacity(),
            )
        })
        .unwrap();
    assert_eq!(caps, (8000, 4000));
}

fn fill(shop: &Workshop, spot: BlockPos, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.read_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

#[test]
fn a_mixer_stirs_powder_into_slurry_without_loss() {
    // 水 1000 毫升加 2 份石英粉得 1000 毫升石英浆料；体积与粉量一进一出，逐份守恒。
    let (mut shop, spot) = place("base:mixer_t2");
    fill(&shop, spot, "water", 1000);
    let q = item(&shop, "powder_quartz");
    shop.with_machine(spot, |m| ItemIo::insert(m, q, 2))
        .unwrap();
    shop.advance(5_000).unwrap();
    assert_eq!(
        tank_out(&shop, spot, 0),
        Some(("quartz_slurry".into(), 1000))
    );
}

#[test]
fn a_centrifuge_splits_slurry_back_into_water_and_powder() {
    let (mut shop, spot) = place("base:centrifuge_t2");
    fill(&shop, spot, "clay_slurry", 1000);
    shop.advance(6_000).unwrap();
    assert_eq!(tank_out(&shop, spot, 0), Some(("water".into(), 1000)));
    let clay = item(&shop, "powder_clay");
    assert_eq!(
        shop.read_machine(spot, |m| m.output.count(clay)).unwrap(),
        2
    );
}

#[test]
fn a_mixer_dissolves_sulfur_and_a_centrifuge_gives_it_back() {
    let (mut shop, spot) = place("base:mixer_t2");
    fill(&shop, spot, "water", 1000);
    let s = item(&shop, "powder_sulfur");
    shop.with_machine(spot, |m| ItemIo::insert(m, s, 2))
        .unwrap();
    shop.advance(5_000).unwrap();
    assert_eq!(
        tank_out(&shop, spot, 0),
        Some(("sulfur_solution".into(), 1000))
    );
    let (mut shop, spot) = place("base:centrifuge_t2");
    fill(&shop, spot, "sulfur_solution", 1000);
    shop.advance(6_000).unwrap();
    assert_eq!(tank_out(&shop, spot, 0), Some(("water".into(), 1000)));
    let s = item(&shop, "powder_sulfur");
    assert_eq!(shop.read_machine(spot, |m| m.output.count(s)).unwrap(), 2);
}
