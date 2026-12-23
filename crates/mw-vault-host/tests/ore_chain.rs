//! 1 亿档整条链：三台一型钻机在铁、铜、锡矿根上挖矿，经库网进五台并行熔炉，锭经库网进五台致密压缩机，
//! 致密核备齐后逐层装配成储能塔核心。
//!
//! 期望值手算：一型钻机每秒 1000 件，矿根成分为主矿七、伴生二、痕量一。三台合计每秒铁 900、铜 900、
//! 锡 700、锌 100、镍 100。储能塔核心要铁、铜、锡核各 2304 颗，锌、镍核各 1152 颗，每颗 1 万锭。
//! 铁、铜走 3 矿出 2 锭的熔炼，各需 3456 万矿（38400 秒）；锡需 2304 万矿（32915 秒）；
//! 锌、镍一比一，各需 1152 万矿（115200 秒，32 小时）。整链由锌和镍决定。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_logistics::site::Containers;
use mw_mod_vault::disk_for;
use mw_power::SourceKind;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::VaultNet;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// `(金属, 矿石, 锭, 需要的致密核数)`。
const METALS: [(&str, &str, &str, u64); 5] = [
    ("iron", "iron_ore", "iron_ingot", 2304),
    ("copper", "copper_ore", "copper_ingot", 2304),
    ("tin", "tin_ore", "ingot_tin", 2304),
    ("zinc", "zinc_ore", "ingot_zinc", 1152),
    ("nickel", "nickel_ore", "ingot_nickel", 1152),
];
/// 铁、铜、锡的矿根。
const ROOTS: [&str; 3] = ["ore_root_0", "ore_root_1", "ore_root_3"];
/// 一层装配：`(产物, 每份配料, 要做几个)`。
type Step = (&'static str, &'static [(&'static str, u32)], u64);

/// 头一台钻机前面的导入口，从它读库存。
const TERM: BlockPos = at(DRILL_X, 4, 3);
const RACK: BlockPos = at(1, 5, 2);
const ASSEMBLER: BlockPos = at(60, 4, 4);
/// 钻机主格的横坐标，动力站和振动筛依次贴在东边。
const DRILL_X: i32 = -22;
/// 压缩机主格的横坐标。
const PRESS_X: i32 = 30;
/// 炉膛段主格的横坐标，加料塔和出锭段依次贴在东边。
const HEARTH_X: i32 = 10;

/// 每种金属一排熔炉和压缩机的起始纵坐标。
fn lane(i: usize) -> i32 {
    4 + 14 * i as i32
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_worldgen::palette::Palette::register(&mut reg).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    mw_vault::register_vault_blocks(&mut reg).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    reg
}

/// 全部方块与要供电的电源位置。压缩机占 11×11×11，钻机占 5×8×6，主格都在正面底下正中，
/// 所以各排隔 14 格，接口和电缆贴在整机外面。
fn layout() -> (BTreeMap<BlockPos, &'static str>, Vec<BlockPos>) {
    let mut out = BTreeMap::new();
    let mut sources = Vec::new();
    for (i, root) in ROOTS.into_iter().enumerate() {
        let z = lane(i);
        out.insert(at(DRILL_X, 3, z), root);
        out.insert(at(DRILL_X, 4, z), "bulk_drill_t1");
        out.insert(at(DRILL_X + 6, 4, z), "drill_power");
        out.insert(at(DRILL_X + 12, 4, z), "drill_shaker");
        out.insert(at(DRILL_X - 1, 4, z + 6), "plant_control:south");
        out.insert(at(DRILL_X + 2, 4, z + 6), "plant_power:south");
        out.insert(at(DRILL_X - 1, 4, z - 1), "cable_t5");
        out.insert(at(DRILL_X, 4, z - 1), "vault_port_in");
        sources.push(at(DRILL_X - 1, 3, z - 1));
    }
    for i in 0..METALS.len() {
        let z = lane(i);
        // 炉膛段正面导入、导出和电缆，东边贴加料塔和出锭段，背后贴柜子。
        out.insert(at(HEARTH_X, 4, z), "bulk_furnace_t1");
        out.insert(at(HEARTH_X + 5, 4, z), "bulk_hopper");
        out.insert(at(HEARTH_X + 11, 4, z), "bulk_tap");
        out.insert(at(HEARTH_X - 1, 4, z + 6), "plant_control:south");
        out.insert(at(HEARTH_X + 2, 4, z + 6), "plant_power:south");
        out.insert(at(HEARTH_X, 4, z - 1), "vault_port_out");
        out.insert(at(HEARTH_X - 1, 4, z - 1), "vault_port_in");
        out.insert(at(HEARTH_X + 1, 4, z - 1), "cable_t5");
        sources.push(at(HEARTH_X + 1, 3, z - 1));
        // 压缩机：正面导出和电缆，背面导入；东边贴液压站和装料段，柜子贴在背面两头。
        out.insert(at(PRESS_X, 4, z), "dense_compressor");
        out.insert(at(PRESS_X + 9, 4, z), "press_pump");
        out.insert(at(PRESS_X + 16, 4, z), "seed_loader");
        out.insert(at(PRESS_X - 3, 4, z + 11), "plant_control:south");
        out.insert(at(PRESS_X + 3, 4, z + 11), "plant_power:south");
        out.insert(at(PRESS_X, 4, z - 1), "vault_port_out");
        out.insert(at(PRESS_X, 4, z + 11), "vault_port_in");
        out.insert(at(PRESS_X - 1, 4, z - 1), "cable_t5");
        sources.push(at(PRESS_X - 1, 3, z - 1));
    }
    // 每排前面一条干线，后一排的正好接住前一排压缩机的背面。
    for i in 0..=METALS.len() {
        out.extend((DRILL_X..=PRESS_X).map(|x| (at(x, 4, lane(i) - 2), "vault_line_trunk")));
    }
    out.extend((lane(0) - 2..=lane(5) - 2).map(|z| (at(1, 4, z), "vault_line_trunk")));
    // 没有控制核的网只带 8 台设备。
    out.insert(at(0, 4, lane(0) - 2), "vault_hub_core");
    out.insert(RACK, "vault_rack");
    out.insert(ASSEMBLER, "assembler_t5");
    // 工位背后贴着控制柜和配电柜，缺了不开工。
    out.insert(at(58, 4, 10), "plant_control:south");
    out.insert(at(61, 4, 10), "plant_power:south");
    out.insert(at(60, 3, 4), "cable_t5");
    sources.push(at(60, 2, 4));
    (out, sources)
}

#[test]
fn the_first_tier_core_is_built_from_three_drills() {
    let reg = registry();
    let (items, recipes) = mw_content::endgame_items().unwrap();
    let catalog = mw_content::endgame_items().unwrap().0;
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();

    let mut world = World::new();
    for z in 0..5 {
        for x in -2..4 {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
        }
    }
    world.drain_events();
    let spec = SiteSpec {
        tier: 5,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 1000,
        },
    };
    let (blocks, sources) = layout();
    let sites: Vec<_> = sources.iter().map(|&p| (p, spec)).collect();
    state
        .industry
        .shop
        .factory
        .set_site_terminals_for("test", &sites);
    for (&pos, name) in &blocks {
        world.set_block(pos, reg.lookup(&format!("base:{name}")).unwrap());
    }
    let events = world.drain_events();
    let mut chests = Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);
    let factory = &mut state.industry.shop.factory;
    for source in sources {
        let i = factory.power.site_source(source).unwrap();
        factory.plant.grid_mut().set_free_output(i, 1000);
    }

    let mut net = VaultNet::new(&reg);
    net.apply(&world, &events, &events);
    for slot in 0..8 {
        net.racks()
            .insert(RACK, slot, disk_for("vault_disk_7").unwrap())
            .unwrap();
    }
    let id = |key: &str| catalog.id(key).unwrap_or_else(|| panic!("没有物品 {key}"));
    for (i, &(_, ore, ingot, _)) in METALS.iter().enumerate() {
        let z = lane(i) - 1;
        let control = state.plant_piece(at(HEARTH_X - 1, 4, z + 7)).unwrap();
        assert!(control.lacking.is_empty(), "第 {i} 排炉子缺配套");
        let control = state.plant_piece(at(PRESS_X - 3, 4, z + 12)).unwrap();
        assert!(control.lacking.is_empty(), "第 {i} 排压机缺配套");
        net.use_port(at(HEARTH_X, 4, z), "base:vault_port_out", Some(id(ore)));
        net.use_port(at(PRESS_X, 4, z), "base:vault_port_out", Some(id(ingot)));
    }

    let core = |metal: &str| id(&format!("dense_core_{metal}")).0;
    let mut seconds = 0;
    let mut ready = [0_u64; 5];
    while ready.contains(&0) && seconds < 120_000 {
        net.tick_orders(Some(&mut state), &world, &catalog, 1000);
        state.advance(1000).unwrap();
        seconds += 1;
        if seconds % 100 == 0 {
            let stock = net.stock(TERM).unwrap();
            for (at, &(metal, .., want)) in ready.iter_mut().zip(&METALS) {
                if *at == 0 && stock.total(Medium::Item, core(metal)) >= want {
                    *at = seconds;
                }
            }
        }
    }
    eprintln!("五种致密核备齐的秒数 {ready:?}");
    // 手算下限 38400、38400、32915、115200、115200 秒；在制的几批最多再拖几百秒。
    for (got, low) in ready.iter().zip([38_400, 38_400, 32_900, 115_200, 115_200]) {
        assert!((low..=low + 800).contains(got), "{ready:?}");
    }

    // 装配：12×12 个核架、12 个核块、1 个核阵、1 个核心。致密核从库里取出放进组装机。
    let mut bag: BTreeMap<u32, u64> = METALS
        .iter()
        .map(|&(metal, .., want)| (core(metal), want))
        .collect();
    let steps: [Step; 4] = [
        (
            "dense_frame",
            &[
                ("dense_core_iron", 16),
                ("dense_core_copper", 16),
                ("dense_core_tin", 16),
                ("dense_core_zinc", 8),
                ("dense_core_nickel", 8),
            ],
            144,
        ),
        ("dense_block", &[("dense_frame", 12)], 12),
        ("dense_matrix", &[("dense_block", 12)], 1),
        ("vault_core", &[("dense_matrix", 1)], 1),
    ];
    let mut assembling = 0;
    for (made, parts, count) in steps {
        let out = id(made).0;
        let mut done = 0;
        // 组装机按库存自动选时会先挑别的用致密核的配方，这里和玩家一样指定配方。
        let shop = &mut state.industry.shop;
        let recipes = shop.recipes_at(ASSEMBLER);
        let wanted = recipes.iter().find(|r| r.outputs[0].0 == out).unwrap().id;
        shop.set_recipe_choice(ASSEMBLER, Some(wanted)).unwrap();
        while done < count {
            let factory = &mut state.industry.shop.factory;
            let machine = factory.machines.machine_at(ASSEMBLER).unwrap();
            for &(part, n) in parts {
                let part = id(part).0;
                let held = factory.plant.machine(machine).input.count(part);
                let left = bag.entry(part).or_default();
                let add = u64::from(n.saturating_sub(held)).min(*left);
                let taken = factory
                    .plant
                    .machine_mut(machine)
                    .input
                    .insert(part, add as u32);
                *left -= u64::from(taken);
            }
            state.advance(1000).unwrap();
            assembling += 1;
            assert!(assembling < 2_000, "装配停在 {made} {done}/{count}");
            let factory = &mut state.industry.shop.factory;
            let ready = factory.plant.machine(machine).output.count(out);
            if ready > 0 {
                factory
                    .plant
                    .machine_mut(machine)
                    .output
                    .extract(out, ready);
                *bag.entry(out).or_default() += u64::from(ready);
                done += u64::from(ready);
            }
        }
    }
    eprintln!("装配用时 {assembling} 秒");
    assert_eq!(bag[&id("vault_core").0], 1);
    assert!(bag.iter().all(|(&k, &n)| n == 0 || k == id("vault_core").0));
}
