//! 工业分片装配：物品数、编号稳定、标识唯一、报告统计。预期数字由分片目录独立统计。

mod legacy_support;

use std::collections::BTreeSet;
use std::path::Path;

use legacy_support::{new_base_items, placeholders_owned_by_base};
use mw_content::shard::load_dir;
use mw_content::shard_items::{append_shard_items, is_pack_owned, item_key, INDUSTRY_GROUPS};
use mw_items::{Catalog, ItemRegistry};

const PREFIXES: [&str; 6] = [
    "industry-",
    "power-",
    "logistics-",
    "world-",
    "tools-",
    "bio-",
];
/// 暂不接入的分组：其物品在 `data/catalog` 登记册里仍记为“尚未存在”，须与登记册同批改动。
const NOT_WIRED: [&str; 1] = ["bio-misc-later"];

/// 已接入的工具类后期分组；其余工具类分组（含首版）尚未接线。
const TOOLS_WIRED: [&str; 31] = [
    "tools-animated-doors-later",
    "tools-area-builder-later",
    "tools-base-turrets-later",
    "tools-block-variants-later-1",
    "tools-block-variants-later-2",
    "tools-blueprint-projection-later",
    "tools-catwalks-later",
    "tools-claims-and-homes-later",
    "tools-coin-exchange-later",
    "tools-display-furniture-later",
    "tools-expedition-pack-later",
    "tools-floodlights-later",
    "tools-floor-markings-later",
    "tools-guide-pages-later",
    "tools-hostile-fauna-later",
    "tools-inventory-sorting-later",
    "tools-look-at-info-later",
    "tools-map-waypoints-later",
    "tools-misc-later-1",
    "tools-misc-later-2",
    "tools-mob-variants-later",
    "tools-modular-armor-later",
    "tools-modular-tools-later",
    "tools-neutral-anger-later",
    "tools-powered-suit-later",
    "tools-puzzle-vaults-later",
    "tools-quest-guidance-later",
    "tools-reward-bags-later",
    "tools-tool-material-traits-later",
    "tools-trophies-later",
    "tools-utility-blocks-later",
];

fn wired(group: &str) -> bool {
    let tools_later = !group.starts_with("tools-") || TOOLS_WIRED.contains(&group);
    PREFIXES.iter().any(|p| group.starts_with(p)) && tools_later && !NOT_WIRED.contains(&group)
}

fn wired_entries(kind: &str) -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let shards = load_dir(&dir).unwrap();
    // 接入顺序即分组表顺序，与装配函数读取 INDUSTRY_GROUPS 的顺序一致。
    INDUSTRY_GROUPS
        .iter()
        .filter(|g| wired(g.name))
        .flat_map(|g| {
            shards
                .iter()
                .find(|s| s.group == g.name)
                .unwrap_or_else(|| panic!("缺少分组 {}", g.name))
                .entries
                .iter()
        })
        .filter(|e| e.kind == kind)
        .map(|e| e.id.clone())
        .collect()
}

#[test]
fn group_table_matches_every_industry_directory() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/shards");
    let on_disk: BTreeSet<String> = load_dir(&dir)
        .unwrap()
        .into_iter()
        .map(|s| s.group)
        .filter(|g| wired(g))
        .collect();
    let table: BTreeSet<String> = INDUSTRY_GROUPS.iter().map(|g| g.name.to_owned()).collect();
    assert_eq!(on_disk, table);
}

#[test]
fn default_items_gain_exactly_the_shard_items_after_the_old_table() {
    let all_items = wired_entries("item");
    let unique: BTreeSet<&String> = all_items.iter().collect();
    assert_eq!(unique.len(), all_items.len(), "分片物品标识须唯一");
    // 与旧表重复的 10 个分片物品登记为别名，不占新编号。
    let (aliased, items): (Vec<_>, Vec<_>) = all_items
        .into_iter()
        .partition(|id| mw_content::shard_alias::is_alias(item_key(id)));
    assert_eq!(aliased.len(), 10);
    // 归属玩法包的 5 个物品条目（milk、egg、fodder、seed_wheat、produce_wheat）不由分片追加，由玩法包登记。
    let (owned, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|id| is_pack_owned(item_key(id)));
    assert_eq!(owned.len(), 5);
    let (reg, recipes) = mw_content::default_items().unwrap();
    // 终局与魔法分组追加在表尾：item 条目 98 + 180，block 条目的放置物品 149 + 126（推导见 legacy_catalog）。
    const EXTRA: usize = (98 + 180) + (149 + 126);
    // 旧表 355 项，加上冻结之后的底座物品（从主题文件里数），再加分片物品。
    // 库网五至七级组件与盘 12 项、巨库方块 3 项，接在库网表尾。
    let legacy = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let old = 355 + new_base_items(&legacy).len() + 12 + 3
        // 机械传动：传动轴、齿轮箱、传送带、机械臂。
        + 4;
    // 机器壳的放置物品接在分片物品之后：233 个机器壳方块（另有洁净车间 6 个、手摇发电机 1 个），其中 8 个已有同名物品。
    // 后期分组：145 个新机器壳放置物品（147 减 electrolyzer_t1、water_pump_t1）、44 个物流占位方块的放置物品。
    // 生物类后期分组的 54 个占位方块（场地 23、机器 31）也各有放置物品，接在工具类之后。
    // 生物类首期 14 个分组的 91 个占位方块（93 减去归属玩法包的 trough、pen_fence）也各有放置物品。
    assert_eq!(
        reg.len(),
        old + items.len()
            + 1
            // 最后 +4：池式大堆芯的控制器与格架、整机汽轮机组与乏燃料水池的控制器。
            + (233 + 6 + 1 - 8 + 145 + 28 + 15 - 4 + 4)
            // 与底座物品同名的占位方块改由底座登记，物流分片不再追加。
            + (51 + 44 + 49 + 91 + 54 + 91 - placeholders_owned_by_base())
            + 2
            + 3
            // 工厂控制器与控制线缆。
            + 2
            + EXTRA
    );
    // 再接物流方块的 51 个放置物品：三档箱、两档罐、八档大容量罐、三种物品管各八档，加筛管、限量管、抽取管与驱动件与传输节点，再加分叉管与分拣管，以及三种抽屉柜与联柜器。
    let mut keys = BTreeSet::new();
    for (i, id) in items.iter().enumerate() {
        let key = item_key(id);
        assert!(keys.insert(key.to_owned()));
        let got = reg.id(key).unwrap_or_else(|| panic!("缺少 {key}"));
        assert_eq!(
            got.0 as usize,
            old + i,
            "{key} 应接在旧表之后并保持分片顺序"
        );
    }
    for (alias, target) in mw_content::shard_alias::SHARD_ALIASES {
        let (a, t) = (reg.id(alias), reg.id(target));
        assert!(t.is_some() && a == t, "{alias} 应解析为旧物品 {target}");
        assert!(t.unwrap().0 < old as u32, "{target} 应是旧表物品");
    }
    assert!(recipes.all().len() > 261);
    assert!(recipes.all().iter().all(|r| !r.id.is_empty()));
}

#[test]
fn report_counts_match_independent_tallies() {
    let known = {
        let mut c = Catalog::default();
        mw_sandbox::append_items(&mut c).unwrap();
        mw_content::append_region_items(&mut c).unwrap();
        mw_machine::append_items(&mut c).unwrap();
        mw_vault::append_items(&mut c).unwrap();
        c.build().unwrap().0
    };
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    let r = append_shard_items(&mut c, &known, INDUSTRY_GROUPS).unwrap();
    assert_eq!(r.aliased, 10);
    // 物品条目 = 全部 item 条目 - 10 个别名 - 5 个归属玩法包的条目（milk、egg、fodder、seed_wheat、produce_wheat）。
    assert_eq!(r.items_added, wired_entries("item").len() - 10 - 5);
    // 厂房化：加 28 个厂房方块，去掉 4 个旧微型洁净舱控制器。
    assert_eq!(r.shell_items_added, 225 + 6 + 1 + 145 + 28 + 15 - 4 + 4);
    // 物流方块放置物品：51 + 44 + 49 + 91 + 54，另加生物类首期 14 个分组的 91 个占位方块。
    // 与底座物品同名的已由底座登记，不再追加；加 2 是控制器与控制线缆。
    assert_eq!(
        r.logistics_items_added,
        51 + 44 + 49 + 91 + 54 + 91 - placeholders_owned_by_base() + 2
    );
    assert_eq!(r.materials_skipped, wired_entries("material").len());
    assert_eq!(r.blocks_skipped, wired_entries("block").len());
    // 徒手配方 30 条（#1427）。机器配方按分片目录统计：压碎机 140、成型机 42、车床 24、
    // 压板机 24、拉丝机 21，共 251 条，均有暂定平衡表里的工位。
    assert_eq!(r.recipes_added, 30 + 140 + 42 + 24 + 24 + 21);
    // 机器壳放置物品 225 个各一条暂定配方：有上一档同类机器的 38 台走工作台升级，其余 187 走装配机，
    // 洁净车间 6 个壳另走装配机（共 193）。
    // 38 = 原 30 台，加洗选机 2 至 4 档 3 台、分离机 4 至 6 档 3 台、熔炉 2 至 3 档 2 台。
    // 冷却器 3 至 4 档 2 台（上一档是已有的二档冷却器）也走工作台升级，工作台共 40；
    // 装配机 = 231 - 40 = 191（主线 193 减去这 2 台）。
    // 合金炉 2 至 5 档 4 台（上一档是一档合金炉）也走工作台升级。
    // 两种水车和风车不经装配机，最后再加 3；五档压板机改由装配机装出，减 1。
    assert_eq!(
        r.shell_recipes.workbench,
        30 + 3 + 3 + 2 + 2 + 4 + 3 + 4 + 3 - 1
    );
    // 手摇发电机是零档，没有上一档，走装配机，再加 1。
    // 后期分组的 145 个新壳全部走装配机。
    // 其中合金炉 2 至 5 档 4 台改走工作台升级，所以后期壳里走装配机的是 145 - 4。
    assert_eq!(
        r.shell_recipes.assembler,
        195 - 8 - 2 + 6 + 1 + 145 - 4 - 3 - 4
            // 五档压板机是压板线的主机架，由装配机装出。
            + 1
            // 创造电源、天然矿石和地热热源 5 个、炼钢中间态 2 个，都不给装配机配方
            - 8
            // 厂房方块：终端 1、反应堆厂房终端 1、过滤单元 3、切割机与光刻机各 3 台、通用外壳与钢坯 10 种、炼钢厂房 7 种；旧微型洁净舱控制器 4 台已移除。
            + 28
            // 芯片工序：半导体厂 7 台设备，封装厂的终端与 7 台设备。
            + 15
            - 4
            // 池式大堆芯的控制器与格架、整机汽轮机组与乏燃料水池的控制器。
            + 4
            // 两种水车和风车在工作台做。
            - 3
    );
    // 合金炉配方：青铜、黄铜、琥珀金、镍铬、焊料；铸造控制器工位再各一份。
    assert_eq!(r.alloy_recipes, 10);
    // 组件各七档，装配机与组件线各一条；二至六档机壳改走流体配方，少 10 条。菌种样本手工 1 条。
    assert_eq!(
        (r.component_recipes, r.culture_recipes),
        (4 * 7 * 2 - 10, 1)
    );
    // 回收机拆解配方：21 种材料各板、齿轮、杆三种；回收机 3 至 5 档 3 台走工作台升级（上一档是二档回收机）。
    assert_eq!(r.recycle_recipes, 21 * 3);
    // 混合机与离心机：三种混合，各一条混合、一条拆回，共 6 条；混合机与离心机 3 至 4 档各 2 台走工作台升级（上面已计）。
    assert_eq!((r.mix_items_added, r.mix_recipes), (3, 3 * 2));
    // 蜂巢离心 17 条，产出缺失的 3 条（乳白、油润、酒香）跳过。
    assert_eq!(r.comb_recipes, 17 - 3);
    // 农业物品机器：锯木台 2（原木、桦木）、晾晒架 2（香草、辣椒）、纺车 3、织机 1。
    assert_eq!(r.farm_recipes, 2 + 2 + 3 + 1);
    // 充电垫：一档充一级电池 1 条，三档充一至三级 3 条。
    assert_eq!(r.charge_recipes, 1 + 3);
    // 手持工具：线缆钳、空电池、一型与二型区域建造器各 1 条。
    assert_eq!(r.tool_recipes, 4);
    // 热锭物品：铁、铜各一种。
    assert_eq!(r.hot_items_added, 2);
    // 冶炼线暂定机器配方：铁、铜各一条洗选与熔炼，分离只给铁一条，共 5 条。
    assert_eq!(r.ore_recipes, 2 + 1 + 2);
    // 工位无暂定平衡：三代晶片各 1 条，加生物类首期 bio-wild-flora 的 2 条（绳子用工作台、粘合胶用熔炉，两工位都不在平衡表）。
    assert_eq!(
        r.recipes_skipped.get("工位无暂定平衡").copied(),
        Some(3 + 2)
    );
    // 其余被跳过的：8 条带 outputs_milli 等附加字段加洁净车间 3 条，1 条格式不符。
    // 后期分组只有一条配方挂在 item 条目上：industry-ore-later 的 grinding_ball（钢板 1 换 4 个，
    // 带 suggested、duration 等附加字段），所以附加字段一类再加 1。
    // 生物类后期分组的 102 条配方（蜂巢离心 17、菜肴 30+30+25 条）都带 unit、machine 等附加字段，同样跳过。
    // 生物类首期分组的 85 条配方（培育 8、菜肴 30+30+10、其余 7）同样带附加字段，跳过。
    // 引用归属玩法包键的配方只有 bio-cls-machine-later 的两条（液化机、晒架），都先因工位无平衡而跳过，“未登记物品”计数不变。
    assert_eq!(
        r.recipes_skipped.get("带附加规则字段").copied(),
        Some(8 + 3 + 1 + 102 + 85)
    );
    assert_eq!(r.recipes_skipped.get("配方格式不符").copied(), Some(1));
    c.build().unwrap();
}
