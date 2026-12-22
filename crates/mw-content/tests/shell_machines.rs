//! 机器壳的行为映射与暂定合成配方。预期数量由目录与机器族独立推导，不从实现回填。

use mw_content::shard_blocks::{register_shell_blocks, shell_blocks};
use mw_content::shard_items::{mapped_shell_keys, shell_tier, UPGRADE_PARTS};
use mw_content::{default_items, Content};
use mw_items::{Grid, ItemStack, Kind};
use mw_world::{BlockId, BlockRegistry, Registry};
use std::collections::BTreeSet;

fn registry(with_shells: bool) -> Registry {
    let mut reg = Registry::new();
    let mut stone = mw_world::BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    if with_shells {
        register_shell_blocks(&mut reg).unwrap();
        // 一档离心机的方块来自生物分组，由物流占位方块表登记。
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        // 终局机器（致密压缩机、星核燃料合成器）的方块来自终局包，随工厂线一起装。
        mw_content::shard_extra::register_extra_blocks(
            &mut reg,
            mw_content::shard_items::ENDGAME_GROUPS,
        )
        .unwrap();
    }
    reg
}

#[test]
fn every_shell_item_has_exactly_one_provisional_recipe() {
    let (items, recipes) = default_items().unwrap();
    let shells = shell_blocks().unwrap();
    let mut made = 0;
    for s in &shells {
        let id = items.id(&s.key).unwrap();
        let makers = recipes.makers(id);
        // 旧表里已有来源的壳（如压板机、压碎机）不新增配方。
        let ours: Vec<_> = makers
            .iter()
            .filter(|r| r.id.starts_with("shardm_shell_"))
            .collect();
        // 创造电源只能从创造物品栏取得，不给任何合成配方。
        if s.key == "creative_source" {
            assert!(makers.is_empty());
            continue;
        }
        assert!(!makers.is_empty(), "{} 没有来源", s.key);
        assert!(ours.len() <= 1, "{} 配方重复", s.key);
        made += ours.len();
    }
    // 全部壳 233 个（industry-/power- 方块），其中 8 个旧方块已有物品，故新增 225 条；另有洁净车间 6 个、手摇发电机 1 个。
    // 后期分组再加 147 个壳（工业 79、电力 68），其中 electrolyzer_t1、water_pump_t1 已有旧物品与旧配方，新增配方 145 条。
    // 末尾 +12 -4：厂房方块 12 个，旧微型洁净舱控制器 4 个已移除（下同）。
    assert_eq!(shells.len(), 233 + 6 + 1 + 147 + 12 - 4);
    // 创造电源不给配方，少 1 条。
    assert_eq!(made, 225 + 6 + 1 + 145 - 1 + 12 - 4);
    assert_eq!(
        recipes
            .all()
            .iter()
            .filter(|r| r.id.starts_with("shardm_shell_"))
            .count(),
        225 + 6 + 1 + 145 - 1 + 12 - 4
    );
}

#[test]
fn recipe_split_follows_machine_families() {
    let (_, recipes) = default_items().unwrap();
    let workbench: BTreeSet<&str> = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_shell_") && r.station == "workbench")
        .map(|r| r.id.trim_start_matches("shardm_shell_"))
        .collect();
    // 五类加工机各 2 至 5 档（4 台）、装配机 2 至 7 档（6 台）、储能 2 台、光伏 2 台。
    let mut want = BTreeSet::new();
    for stem in ["press", "crusher", "lathe", "wire_drawer", "former"] {
        for t in 2..=5 {
            want.insert(format!("{stem}_t{t}"));
        }
    }
    (2..=7).for_each(|t| {
        want.insert(format!("assembler_t{t}"));
    });
    for k in [
        "battery_t2",
        "battery_t3",
        "solar_panel_t2",
        "solar_panel_t3",
    ] {
        want.insert(k.to_string());
    }
    // 冶炼线：洗选机 2 至 4 档、分离机 4 至 6 档、熔炉 2 至 3 档，各自的第一档没有上一档。
    for k in [
        "washer_t2",
        "washer_t3",
        "washer_t4",
        "separator_t4",
        "separator_t5",
        "separator_t6",
        "furnace_t2",
        "furnace_t3",
        // 冷却器 3 至 4 档，上一档是旧表已有的二档冷却器。
        "cooler_t3",
        "cooler_t4",
        "alloyer_t2",
        "alloyer_t3",
        "alloyer_t4",
        "alloyer_t5",
        "recycler_t3",
        "recycler_t4",
        "recycler_t5",
        "mixer_t3",
        "mixer_t4",
        "centrifuge_t3",
        "centrifuge_t4",
    ] {
        want.insert(k.to_string());
    }
    assert_eq!(want.len(), 51);
    assert_eq!(
        workbench,
        want.iter().map(String::as_str).collect::<BTreeSet<_>>()
    );
    // 其余走装配机，数量为 225 - 40。
    let asm = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_shell_") && r.station == "assembler")
        .count();
    // 其余走装配机：225 个壳减 40 台升级，加洁净车间的 6 个壳。
    // 手摇发电机是零档，走装配机，再加 1。
    // 后期分组的 145 个新壳都没有行为映射与上一档升级关系，全部走装配机。
    // 创造电源不给配方，少 1 条。
    assert_eq!(asm, 185 + 6 + 1 + 145 - 4 - 3 - 4 - 1 + 12 - 4);
    // 行为映射：升级配方 40 台，起始档 3 台（洗选机、分离机、二档冷却器），洁净车间 4 台，
    // 装配线 5 台，冶炼结构无配方口 5 个（物料入、出，流体入，耗材，排放）。合金炉 5 台（升级 4 加起始档 1）。共 62。
    let mut want_mapped = want;
    for k in [
        "washer_t1",
        "separator_t3",
        "cooler_t2",
        "alloyer_t1",
        "recycler_t2",
        "mixer_t2",
        "centrifuge_t1",
        "sawmill_t1",
        "drying_rack",
        "spinner",
        "loom",
        "charge_pad_t1",
        "charge_pad_t3",
        "centrifuge_t2",
    ] {
        want_mapped.insert(k.to_string());
    }
    // 洁净车间控制器带蒸馏水罐，行为映射在化工表里，不在这张表里。
    want_mapped.extend((3..=7).map(|t| format!("assembly_line_controller_t{t}")));
    want_mapped.extend((2..=7).map(|t| format!("port_fluid_in_t{t}")));
    for k in ["item_in", "item_out", "fluid_in_t1", "supply", "exhaust"] {
        want_mapped.insert(format!("port_{k}"));
    }
    // 并行结构控制器（成型族、选矿族）2 至 6 档各 5 台，一座结构覆盖几种工艺。
    for fam in ["forming_controller", "ore_complex_controller"] {
        (2..=6).for_each(|t| {
            want_mapped.insert(format!("{fam}_t{t}"));
        });
    }
    // 组件线控制器 3 至 7 档 5 台。
    want_mapped.extend((3..=7).map(|t| format!("component_line_controller_t{t}")));
    // 终局包的两台配方机器与微粒收集器（不在机器壳分片里，方块由终局分片登记）。
    want_mapped.extend(
        "dense_compressor star_fuel_synthesizer particle_collector star_forge_fuel_port star_forge_item_in star_forge_hot_out"
            .split(' ')
            .map(String::from),
    );
    let resolver = "sample_port output_port medium_in medium_out medium_mixer";
    want_mapped.extend(resolver.split(' ').map(|k| format!("resolver_{k}")));
    want_mapped.insert("hot_medium_cooler".into()); // 以上是解析炉的口与配套
    assert_eq!(mapped_shell_keys(), want_mapped.into_iter().collect());
}

#[test]
fn upgrade_recipes_match_their_own_layout_and_cost_rows() {
    let (items, recipes) = default_items().unwrap();
    for r in recipes.all() {
        if !r.id.starts_with("shardm_shell_") || r.station != "workbench" {
            continue;
        }
        let Kind::Shaped { w, h, cells } = &r.kind else {
            panic!("{} 不是定形配方", r.id);
        };
        assert_eq!((*w, *h), (3, 3));
        let mut grid = Grid::new(3, 3);
        for (i, c) in cells.iter().enumerate() {
            grid.cells.set(i, c.map(|item| ItemStack::new(item, 1)));
        }
        // 摆出同样的格子，必须做出自己，不被旧配方抢先匹配。
        assert_eq!(
            grid.find(&recipes).map(|x| x.id.as_str()),
            Some(r.id.as_str())
        );
        let key = r.id.trim_start_matches("shardm_shell_");
        let tier = shell_tier(key);
        let cable = items.id(&format!("cable_t{tier}")).unwrap();
        assert_eq!(cells.iter().flatten().filter(|&&c| c == cable).count(), 1);
        if !key.starts_with("solar_panel") {
            let circuit = items.id("circuit").unwrap();
            let &(_, _, _, circuits) = UPGRADE_PARTS.iter().find(|p| p.0 == tier).unwrap();
            assert_eq!(
                cells.iter().flatten().filter(|&&c| c == circuit).count() as u32,
                circuits
            );
            // 九格：中心上一档机器 1，电缆 1，其余七份零件。
            assert_eq!(cells.iter().flatten().count(), 9);
        }
    }
    for (tier, plates, gears, circuits) in UPGRADE_PARTS {
        assert_eq!(plates + gears + circuits, 7, "档 {tier} 外圈须恰为七份零件");
    }
}

#[test]
fn every_shell_item_is_reachable_from_raw_resources() {
    let (items, recipes) = default_items().unwrap();
    let raw = "log cobble sand coal copper_ore iron_ore stone glass";
    let mut have: BTreeSet<_> = raw.split_whitespace().filter_map(|k| items.id(k)).collect();
    loop {
        let before = have.len();
        for r in recipes.all() {
            let station_ok = matches!(r.station.as_str(), "hand" | "workbench")
                || items.id(&r.station).is_some_and(|s| have.contains(&s));
            if station_ok && r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if have.len() == before {
            break;
        }
    }
    let missing: Vec<_> = shell_blocks()
        .unwrap()
        .into_iter()
        .filter(|s| s.key != "creative_source")
        .filter(|s| !have.contains(&items.id(&s.key).unwrap()))
        .map(|s| s.key)
        .collect();
    assert!(missing.is_empty(), "从原料够不到的机器壳：{missing:?}");
}

#[test]
fn shell_behaviors_install_on_the_full_registry_and_skip_on_old_ones() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    assert!(c.skipped_blocks().is_empty(), "{:?}", c.skipped_blocks());
    // 高档压板机与一档压板机跑同一批配方，数量等于目录里压板配方数。
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let t1 = Content::load(&items, &recipes, &full).unwrap();
    assert!(!t1.recipes_for(id("press")).is_empty());
    for t in 2..=5 {
        let ids = |b: BlockId, c: &Content| -> Vec<u32> {
            c.recipes_for(b).iter().map(|r| r.id).collect()
        };
        assert_eq!(ids(id(&format!("press_t{t}")), &c), ids(id("press"), &t1));
        assert_eq!(
            ids(id(&format!("crusher_t{t}")), &c),
            ids(id("crusher"), &t1)
        );
    }
    assert_eq!(
        c.recipes_for(id("assembler_t7")).len(),
        t1.recipes_for(id("assembler")).len()
    );
    let old = registry(false);
    let c = Content::load_shell(&items, &recipes, &old).unwrap();
    // 只装旧方块的宿主不报错，只跳过映射里的壳：38 台加工机、2 块光伏、2 块电池、洁净车间 4、装配线 5、无配方口 5 等。
    // 38 = 原 26 台，加洗选机 4、分离机 4、熔炉 2、冷却器 3 至 4 档 2 台；再加终局三台（致密压缩机、星核燃料合成器、微粒收集器）。
    assert_eq!(
        c.skipped_blocks().len(),
        38 + 2 + 2 + 5 + 5 + 5 + 4 + 6 + 3 + 1 + 4 + 2 + 10 + 5 + 6 + 6 + 3
    );
}

#[test]
fn shell_cables_follow_the_tier_capacity_table() {
    let d: serde_json::Value = serde_json::from_str(mw_content::SHELL_JSON).unwrap();
    let cables = d["cables"].as_array().unwrap();
    assert_eq!(cables.len(), 8);
    for (t, c) in cables.iter().enumerate() {
        assert_eq!(c["block"], format!("base:cable_t{t}"));
        assert_eq!(c["tier"], t);
        assert_eq!(c["capacity"], mw_machine::TIER_CAPACITY[t]);
    }
}
