//! 化工、洁净车间与装配线控制器端到端：放下、接三档光伏与电缆，灌料后按配方产出。
//! 期望值由规则独立推导：分馏收集量取自塔层表（100、300、250、250、100 毫升），
//! 每片晶圆出芯片数取自洁净车间的良率表中间档，装配线同时在制批数等于档位。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo, Machine};
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const NOON_MS: u64 = 200_000;

/// 三档光伏、三档电缆、被测机器依次相邻。
fn place(device: &str) -> (Workshop, BlockPos) {
    build(device, None)
}

/// 同 [`place`]；给出存档时先把时钟推到存档时刻并读档，再放方块，读档前多登记一个方块以改变编号。
fn build(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    if saved.is_some() {
        reg.register(mw_world::BlockDef::solid("test:before_machines", 0))
            .unwrap();
    }
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    match saved {
        Some((time, store)) => {
            shop.advance(time).unwrap();
            assert!(shop.load_blocks(store).is_empty());
        }
        None => shop.advance(NOON_MS).unwrap(),
    }
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, "base:solar_panel_t3"),
        (1, "base:cable_t3"),
        (2, device),
    ] {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn item(shop: &Workshop, key: &str) -> u32 {
    shop.items()
        .id(key)
        .unwrap_or_else(|| panic!("缺物品 {key}"))
        .0
}

fn fill(shop: &mut Workshop, spot: BlockPos, tank: usize, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[tank].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

fn out_tank(shop: &Workshop, spot: BlockPos, i: usize) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

#[test]
fn chem_controller_cracks_heavy_oil_with_hydrogen() {
    let (mut shop, spot) = place("base:chem_controller_t3");
    // 氢只够一批轻裂解（20 毫升），重油有 500 毫升：应出一批 250 毫升轻油。
    fill(&mut shop, spot, 0, "heavy_oil", 500);
    fill(&mut shop, spot, 1, "hydrogen", 20);
    shop.advance(10_000).unwrap();
    assert_eq!(out_tank(&shop, spot, 0), Some(("light_oil".into(), 250)));
    let left = shop
        .read_machine(spot, |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap();
    assert_eq!(left, 250, "500 毫升重油用掉 250");
}

#[test]
fn tower_controller_collects_the_first_layers_and_leaves_residue() {
    // 三档塔按三层：轻气 100、石脑油 300、轻油 250，余下 350 成三号残油。
    let (mut shop, spot) = place("base:tower_controller_t3");
    fill(&mut shop, spot, 0, "crude_oil", 1000);
    shop.advance(20_000).unwrap();
    let want = [
        ("light_gas", 100),
        ("naphtha", 300),
        ("light_oil", 250),
        ("residue_k3", 350),
    ];
    for (i, (f, ml)) in want.into_iter().enumerate() {
        assert_eq!(
            out_tank(&shop, spot, i),
            Some((f.into(), ml)),
            "第 {i} 个出口"
        );
    }
    let total: u32 = want.iter().map(|w| w.1).sum();
    assert_eq!(total, 1000, "体积守恒");
}

#[test]
fn cleanroom_controller_cuts_wafers_and_makes_chips() {
    let (mut shop, spot) = place("base:cleanroom_controller_t3");
    let (rod, wafer, chip) = (
        item(&shop, "rod_silicon"),
        item(&shop, "wafer_g2"),
        item(&shop, "chip_g2"),
    );
    assert_eq!(shop.with_machine(spot, |m| m.insert(rod, 2)), Some(2));
    shop.advance(20_000).unwrap();
    // 两根硅棒各切一片（6 秒一片）。
    assert_eq!(shop.with_machine(spot, |m| m.output.count(wafer)), Some(2));
    // 一片晶圆出 7 颗芯片。
    assert_eq!(shop.with_machine(spot, |m| m.insert(wafer, 1)), Some(1));
    // 没有蒸馏水不开工；灌 100 毫升后才出芯片（一片耗 100 毫升）。
    shop.advance(20_000).unwrap();
    assert_eq!(shop.with_machine(spot, |m| m.output.count(chip)), Some(0));
    fill_water(&mut shop, spot, 100);
    shop.advance(20_000).unwrap();
    assert_eq!(shop.with_machine(spot, |m| m.output.count(chip)), Some(7));
    let left = shop
        .read_machine(spot, |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap();
    assert_eq!(left, 0);
}

fn fill_water(shop: &mut Workshop, spot: BlockPos, ml: u32) {
    let water = shop.fluid_id("distilled_water").unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(water, ml).unwrap();
    })
    .unwrap();
}

#[test]
fn cleanroom_tier_three_does_not_run_the_next_generation() {
    let (mut shop, spot) = place("base:cleanroom_controller_t3");
    let (wafer, chip) = (item(&shop, "wafer_g3"), item(&shop, "chip_g3"));
    shop.with_machine(spot, |m| m.insert(wafer, 1)).unwrap();
    shop.advance(20_000).unwrap();
    assert_eq!(shop.with_machine(spot, |m| m.output.count(chip)), Some(0));
}

#[test]
fn assembly_line_runs_as_many_batches_at_once_as_its_tier() {
    // 同一份料，三档装配线同时做三批，一档位的装配机三档（一槽）一次只做一批。
    let make = |device: &str| {
        let (mut shop, spot) = place(device);
        let (wire, glass, plate, circuit) = (
            item(&shop, "wire"),
            item(&shop, "glass"),
            item(&shop, "iron_plate"),
            item(&shop, "circuit"),
        );
        shop.with_machine(spot, |m| {
            m.insert(wire, 6);
            m.insert(glass, 3);
            m.insert(plate, 3);
        })
        .unwrap();
        // 一批 3 秒、出 2 个电路：留 4 秒余量只够并行的三批做完一轮。
        shop.advance(4_000).unwrap();
        shop.with_machine(spot, |m| m.output.count(circuit))
            .unwrap()
    };
    assert_eq!(make("base:assembly_line_controller_t3"), 6);
    assert_eq!(make("base:assembler_t3"), 2);
}

/// 存档往返：保存当下的机器状态，在另一套编号的新工场里读回，状态完全一致，
/// 之后一同推进也保持一致。
fn assert_reload_keeps(device: &str, feed: impl Fn(&mut Workshop, BlockPos), mid_ms: u64) {
    let (mut shop, spot) = place(device);
    feed(&mut shop, spot);
    shop.advance(mid_ms).unwrap();
    let mut store = MemoryStore::default();
    assert!(shop.save_blocks(&mut store).is_empty());
    let snap = |s: &Workshop| s.read_machine(spot, Machine::capture).unwrap();
    let before = snap(&shop);
    assert!(
        !before.batches.is_empty(),
        "存档时应有在制批次，否则没有测到在制保持"
    );
    let (mut restored, spot2) = build(device, Some((shop.now_ms(), &mut store)));
    assert_eq!(spot, spot2);
    assert_eq!(before, snap(&restored), "读档后状态应一致");
    shop.advance(20_000).unwrap();
    restored.advance(20_000).unwrap();
    assert_eq!(snap(&shop), snap(&restored), "读档后继续推进应一致");
}

#[test]
fn chem_controller_survives_save_and_load_mid_batch() {
    assert_reload_keeps(
        "base:chem_controller_t3",
        |s, p| {
            fill(s, p, 0, "heavy_oil", 500);
            fill(s, p, 1, "hydrogen", 40);
        },
        3_000,
    );
}

#[test]
fn cleanroom_controller_survives_save_and_load_mid_batch() {
    assert_reload_keeps(
        "base:cleanroom_controller_t3",
        |s, p| {
            let w = item(s, "wafer_g2");
            s.with_machine(p, |m| m.insert(w, 2)).unwrap();
            fill_water(s, p, 200);
        },
        3_000,
    );
}

#[test]
fn assembly_line_survives_save_and_load_mid_batch() {
    assert_reload_keeps(
        "base:assembly_line_controller_t3",
        |s, p| {
            let ids = ["wire", "glass", "iron_plate"].map(|k| item(s, k));
            s.with_machine(p, |m| {
                for (id, n) in ids.into_iter().zip([6, 3, 3]) {
                    m.insert(id, n);
                }
            })
            .unwrap();
        },
        1_500,
    );
}
