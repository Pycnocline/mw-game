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
        assert!(!makers.is_empty(), "{} 没有来源", s.key);
        assert!(ours.len() <= 1, "{} 配方重复", s.key);
        made += ours.len();
    }
    // 全部壳 233 个（industry-/power- 方块），其中 8 个旧方块已有物品，故新增 225 条。
    // 另有洁净车间 6 个、手摇发电机 1 个。
    // 后期分组再加 147 个壳（工业 79、电力 68），其中 electrolyzer_t1、water_pump_t1 已有旧物品与旧配方，新增配方 145 条。
    assert_eq!(shells.len(), 233 + 6 + 1 + 147);
    assert_eq!(made, 225 + 6 + 1 + 145);
    assert_eq!(
        recipes
            .all()
            .iter()
            .filter(|r| r.id.starts_with("shardm_shell_"))
            .count(),
        225 + 6 + 1 + 145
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
    ] {
        want.insert(k.to_string());
    }
    assert_eq!(want.len(), 40);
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
    assert_eq!(asm, 185 + 6 + 1 + 145);
    // 行为映射：升级配方 40 台，起始档 3 台（洗选机、分离机、二档冷却器），洁净车间 4 台，
    // 装配线 5 台，冶炼结构无配方口 5 个（物料入、出，流体入，耗材，排放）。共 57。
    let mut want_mapped = want;
    for k in ["washer_t1", "separator_t3", "cooler_t2"] {
        want_mapped.insert(k.to_string());
    }
    (3..=6).for_each(|t| {
        want_mapped.insert(format!("cleanroom_controller_t{t}"));
    });
    (3..=7).for_each(|t| {
        want_mapped.insert(format!("assembly_line_controller_t{t}"));
    });
    for k in ["item_in", "item_out", "fluid_in_t1", "supply", "exhaust"] {
        want_mapped.insert(format!("port_{k}"));
    }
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
    // 只装旧方块的宿主不报错，只跳过。
    let old = registry(false);
    let c = Content::load_shell(&items, &recipes, &old).unwrap();
    // 跳过的恰为映射里的 56 台壳：38 台加工机、2 块光伏、2 块电池，洁净车间 4、装配线 5，
    // 再加无配方口 5 个；电缆与二档冷却器旧表已有。
    // 38 = 原 26 台，加洗选机 4、分离机 4、熔炉 2、冷却器 3 至 4 档 2 台。
    assert_eq!(c.skipped_blocks().len(), 38 + 2 + 2 + 4 + 5 + 5);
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

#[test]
fn smelting_line_machines_share_one_recipe_list_per_station() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let key = |item: u32| items.get(mw_items::ItemId(item)).key.clone();
    // 每个工位的配方条数由 ore_recipes 的表独立数出：洗选 2、分离 1、熔炼 2。
    for (blocks, want) in [
        (vec!["washer_t1", "washer_t2", "washer_t3", "washer_t4"], 2),
        (
            vec![
                "separator_t3",
                "separator_t4",
                "separator_t5",
                "separator_t6",
            ],
            1,
        ),
        (vec!["furnace_t2", "furnace_t3"], 2),
    ] {
        for b in blocks {
            assert_eq!(c.recipes_for(id(b)).len(), want, "{b}");
        }
    }
    // 洗选：3 份粉分出 2 份粉与 1 份尾砂，3000 毫秒，一档功率 1：每 50 毫秒一份，共 60 单位。
    let wash = c
        .recipes_for(id("washer_t1"))
        .iter()
        .find(|r| r.inputs.len() == 1 && key(r.inputs[0].0) == "iron_dust")
        .unwrap();
    let outs: Vec<_> = wash.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("iron_dust".to_owned(), 2), ("tailings".to_owned(), 1)]
    );
    assert_eq!(wash.inputs[0].1, 3);
    assert_eq!(wash.modes[0].duration_ms, 3000);
    assert_eq!(wash.modes[0].power, 60 * 1000 / 3000);
    // 熔炼：3 份矿出 2 份锭与 1 份炉渣，4000 毫秒，功率 1：共 80 单位。
    let smelt = c
        .recipes_for(id("furnace_t3"))
        .iter()
        .find(|r| key(r.inputs[0].0) == "copper_ore")
        .unwrap();
    let outs: Vec<_> = smelt.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("copper_ingot".to_owned(), 2), ("slag".to_owned(), 1)]
    );
    assert_eq!(smelt.modes[0].power, 80 * 1000 / 4000);
    // 分离：4 份尾砂补收 1 份粉，5000 毫秒，功率 2：共 200 单位。
    let sep = &c.recipes_for(id("separator_t6"))[0];
    assert_eq!(
        (key(sep.inputs[0].0), sep.inputs[0].1, sep.outputs.len()),
        ("tailings".to_owned(), 4, 1)
    );
    assert_eq!(sep.modes[0].power, 200 * 1000 / 5000);
}
