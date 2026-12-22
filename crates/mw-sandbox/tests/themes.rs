//! 按主题分开的物品与配方清单：合并没有遗漏，也没有丢掉已有的物品。

use std::collections::BTreeSet;
use std::path::Path;

use mw_sandbox::{builtin, THEMES};
use serde_json::Value;

fn parsed() -> Vec<(&'static str, Value)> {
    THEMES
        .iter()
        .map(|(name, data)| (*name, serde_json::from_str(data).unwrap()))
        .collect()
}

fn names(list: &str, key: &str) -> Vec<String> {
    let entries = |file: &Value| file[list].as_array().unwrap().clone();
    parsed()
        .iter()
        .flat_map(|(_, file)| entries(file))
        .map(|e| e[key].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn registry_is_the_themes_joined_in_order() {
    let (items, recipes) = builtin().unwrap();
    let keys: Vec<_> = items.ids().map(|id| items.get(id).key.clone()).collect();
    assert_eq!(keys, names("items", "key"));
    let ids: Vec<_> = recipes.all().iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, names("recipes", "id"));
}

#[test]
fn every_theme_file_is_listed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/themes");
    let on_disk: BTreeSet<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    let listed: BTreeSet<_> = THEMES.iter().map(|(n, _)| format!("{n}.json")).collect();
    assert_eq!(on_disk, listed, "新主题文件要在 src/themes.rs 里登记");
}

/// 已有物品的名称清单。只防误删，加物品不用改它；确实要删或改名时才一起改。
#[test]
fn known_items_are_still_there() {
    let (items, _) = builtin().unwrap();
    let lost: Vec<_> = include_str!("known_items.txt")
        .lines()
        .filter(|k| items.id(k).is_none())
        .collect();
    assert!(lost.is_empty(), "底座物品不见了：{lost:?}");
}

/// 来处只写给本主题里的物品，写错名字会在这里报错。
#[test]
fn sources_name_items_of_the_same_theme() {
    for (theme, file) in parsed() {
        let own: BTreeSet<_> = file["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["key"].as_str().unwrap())
            .collect();
        for (key, from) in file["sources"].as_object().unwrap() {
            assert!(own.contains(key.as_str()), "{theme} 里没有 {key}");
            assert!(from.as_str().is_some_and(|s| !s.is_empty()), "{key}");
        }
    }
}
