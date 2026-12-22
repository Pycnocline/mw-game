//! 旧表对照测试用的小工具。
//!
//! 物品与配方随时会加，所以各测试不写总数：登记表里声明的每一条都要装进物品表，
//! 已有的名称另有清单防误删（`known_items.txt`、`known_recipes.txt`）。加物品或配方都不用改这里。
#![allow(dead_code)] // 各测试只用其中一部分。

use std::collections::{BTreeMap, BTreeSet};

use mw_content::shard_items::{
    is_pack_owned, item_key, ENDGAME_GROUPS, INDUSTRY_GROUPS, MAGIC_GROUPS,
};
use mw_items::{Catalog, ItemId, ItemRegistry, Kind, Recipe, RecipeRegistry};

pub fn recipe_signature(
    items: &ItemRegistry,
    r: &Recipe,
) -> (String, String, Vec<Option<String>>, String, u32) {
    let key = |id: ItemId| items.get(id).key.clone();
    let kind_keys = match &r.kind {
        Kind::Shapeless(xs) => xs.iter().map(|&id| Some(key(id))).collect(),
        Kind::Shaped { cells, .. } => cells.iter().map(|c| c.map(key)).collect(),
        Kind::Process { inputs, .. } => inputs
            .iter()
            .map(|s| Some(format!("{}:{}", key(s.item), s.count)))
            .collect(),
    };
    (
        r.id.clone(),
        r.station.clone(),
        kind_keys,
        key(r.output.item),
        r.output.count,
    )
}

pub fn is_high_tier_vault(id: &str) -> bool {
    id.starts_with("vault_bulk_")
        || id.starts_with("vault_") && ["_5", "_6", "_7"].iter().any(|t| id.ends_with(t))
}

fn base_names(list: &str, key: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (theme, data) in mw_sandbox::THEMES {
        let file: serde_json::Value = serde_json::from_str(data).unwrap();
        for entry in file[list].as_array().unwrap() {
            let name = entry[key].as_str().unwrap().to_owned();
            assert!(out.insert(name), "{theme} 有重复条目");
        }
    }
    out
}

/// 主题文件里的全部底座物品。
pub fn base_items() -> BTreeSet<String> {
    base_names("items", "key")
}

/// 主题文件里的全部底座配方。
pub fn base_recipes() -> BTreeSet<String> {
    base_names("recipes", "id")
}

/// 分片接入之前的整张表：底座、地区、机器、库网，按装配顺序。
pub fn core_catalog() -> (ItemRegistry, RecipeRegistry) {
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    c.build().unwrap()
}

/// 分片与方块表里声明过、应当能拿在手里的全部物品键。直接读登记表，不经过装配过程。
pub fn declared_items() -> BTreeSet<String> {
    let entries = |groups: &[mw_content::shard_items::ShardGroup], kind: &str| {
        let shards = groups
            .iter()
            .map(|g| mw_content::load_shard(g.json).unwrap());
        shards
            .flat_map(|s| s.entries)
            .filter(|e| e.kind == kind)
            .map(|e| item_key(&e.id).to_owned())
            .collect::<Vec<_>>()
    };
    let mut out = BTreeSet::new();
    for groups in [INDUSTRY_GROUPS, ENDGAME_GROUPS, MAGIC_GROUPS] {
        out.extend(entries(groups, "item"));
    }
    for groups in [ENDGAME_GROUPS, MAGIC_GROUPS] {
        out.extend(entries(groups, "block"));
    }
    out.retain(|k| {
        // 归玩法包或规则模块登记的不在默认表里。
        !is_pack_owned(k) && !mw_content::shard_extra::DECLARED_BY_MODULE.contains(&k.as_str())
    });
    let shells = mw_content::shard_blocks::shell_blocks().unwrap();
    out.extend(shells.into_iter().map(|b| b.key));
    let logistics = mw_content::logistics_blocks::logistics_blocks();
    out.extend(logistics.into_iter().map(|b| b.key));
    out
}

/// 每个工位做每种成品各有几条配方。配方编号会随插入变动，所以按工位和成品认。
pub fn recipe_tally(items: &ItemRegistry, recipes: &RecipeRegistry) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for r in recipes.all() {
        let line = format!("{} {}", r.station, items.get(r.output.item).key);
        *out.entry(line).or_default() += 1;
    }
    out
}

/// 已有的物品和配方一样不少。清单只防误删：确实要删或改名时才改它。
pub fn assert_nothing_lost(items: &ItemRegistry, recipes: &RecipeRegistry) {
    let lost: Vec<_> = include_str!("../known_items.txt")
        .lines()
        .filter(|k| items.id(k).is_none())
        .collect();
    assert!(lost.is_empty(), "物品不见了：{lost:?}");
    let tally = recipe_tally(items, recipes);
    let lost: Vec<_> = include_str!("../known_recipes.txt")
        .lines()
        .filter(|line| {
            let (what, n) = line.rsplit_once(' ').unwrap();
            tally.get(what).copied().unwrap_or(0) < n.parse().unwrap()
        })
        .collect();
    assert!(lost.is_empty(), "配方少了（工位 成品 条数）：{lost:?}");
}

/// 没有配方、但在主题文件里写明来处的底座物品。
pub fn base_sources() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, data) in mw_sandbox::THEMES {
        let file: serde_json::Value = serde_json::from_str(data).unwrap();
        out.extend(file["sources"].as_object().unwrap().keys().cloned());
    }
    out
}
