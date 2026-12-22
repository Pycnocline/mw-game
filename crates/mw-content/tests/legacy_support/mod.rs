//! 旧表对照测试用的小工具。
//!
//! 底座的物品与配方按主题分文件，随时会加。这里直接从主题文件里数，不经过被测的装配过程，
//! 所以加底座物品不用改各测试里的数量。
#![allow(dead_code)] // 各测试只用其中一部分。

use std::collections::BTreeSet;

use mw_items::{ItemId, ItemRegistry, Kind, Recipe};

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

/// 冻结旧表之后才有的底座物品。
pub fn new_base_items(old: &ItemRegistry) -> BTreeSet<String> {
    let mut keys = base_items();
    keys.retain(|k| old.id(k).is_none());
    keys
}

/// 物流分片的占位方块里已由底座登记的个数：放置物品只登记一次，分片不再追加。
pub fn placeholders_owned_by_base() -> usize {
    let base = base_items();
    mw_content::logistics_blocks::logistics_blocks()
        .iter()
        .filter(|b| base.contains(&b.key))
        .count()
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
