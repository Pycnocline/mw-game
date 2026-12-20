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
    assert_eq!(shells.len(), 233);
    assert_eq!(made, 225);
    assert_eq!(
        recipes
            .all()
            .iter()
            .filter(|r| r.id.starts_with("shardm_shell_"))
            .count(),
        225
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
    assert_eq!(want.len(), 30);
    assert_eq!(
        workbench,
        want.iter().map(String::as_str).collect::<BTreeSet<_>>()
    );
    // 其余走装配机，数量为 225 - 30。
    let asm = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_shell_") && r.station == "assembler")
        .count();
    assert_eq!(asm, 195);
    // 行为映射的方块恰好是升级配方的那 30 台。
    let mapped = mapped_shell_keys();
    assert_eq!(mapped, want.into_iter().collect());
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
    // 跳过的恰为行为映射里的 30 台壳：26 台加工机、2 块光伏、2 块电池；电缆旧表已有。
    assert_eq!(c.skipped_blocks().len(), 30);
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
