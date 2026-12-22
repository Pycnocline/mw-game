//! 工业分片装配：物品数、编号稳定、标识唯一、报告统计。应有的条目直接读分片目录与方块表，不写总数。

mod legacy_support;

use std::collections::BTreeSet;
use std::path::Path;

use legacy_support::{core_catalog, declared_items};
use mw_content::shard::load_dir;
use mw_content::shard_items::{append_shard_items, is_pack_owned, item_key, INDUSTRY_GROUPS};
use mw_items::Catalog;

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
    // 浆果在底座里已经有了，分片里的同名条目不再占新编号。
    let core = core_catalog().0;
    let (shared, items): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|id| core.id(item_key(id)).is_some());
    assert_eq!(shared, ["base:berry"]);
    let (reg, recipes) = mw_content::default_items().unwrap();
    for key in declared_items() {
        assert!(reg.id(&key).is_some(), "登记过的 {key} 没有装进物品表");
    }
    // 分片物品紧接在底座、地区、机器、库网之后。
    let old = core_catalog().0.len();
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
    assert!(recipes.all().iter().all(|r| !r.id.is_empty()));
}

#[test]
fn report_counts_match_independent_tallies() {
    let known = core_catalog().0;
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    let r = append_shard_items(&mut c, &known, INDUSTRY_GROUPS).unwrap();
    assert_eq!(r.aliased, 10);
    // 物品条目 = 全部 item 条目 - 10 个别名 - 5 个归属玩法包的条目（milk、egg、fodder、seed_wheat、produce_wheat）
    // - 1 个底座已有的 berry。
    assert_eq!(r.items_added, wired_entries("item").len() - 10 - 5 - 1);
    // 方块的放置物品：分片前没有同名物品的机器壳和物流方块各一个，重名的只登记一次。
    let mut taken: BTreeSet<String> = wired_entries("item")
        .iter()
        .map(|id| item_key(id).to_owned())
        .collect();
    let mut fresh = |key: &String| known.id(key).is_none() && taken.insert(key.clone());
    let shells = mw_content::shard_blocks::shell_blocks().unwrap();
    let shells = shells.iter().filter(|b| fresh(&b.key)).count();
    assert_eq!(r.shell_items_added, shells);
    let logistics = mw_content::logistics_blocks::logistics_blocks();
    let logistics = logistics.iter().filter(|b| fresh(&b.key)).count();
    assert_eq!(r.logistics_items_added, logistics);
    assert_eq!(r.materials_skipped, wired_entries("material").len());
    assert_eq!(r.blocks_skipped, wired_entries("block").len());
    // 徒手配方 30 条（#1427）。机器配方按分片目录统计：压碎机 140、成型机 42、车床 24、
    // 压板机 24、拉丝机 21，共 251 条，均有暂定平衡表里的工位。
    assert_eq!(r.recipes_added, 30 + 140 + 42 + 24 + 24 + 21);
    // 每个新机器壳一条配方，创造电源、天然矿石和炼钢中间态不给。走工作台的是哪些，见 shell_machines 测试。
    // 其余各类配方有没有少，由 known_recipes.txt 核对。
    assert_eq!(
        r.shell_recipes.workbench + r.shell_recipes.assembler,
        shells - mw_content::shard_items::NOT_CRAFTED.len()
    );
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
