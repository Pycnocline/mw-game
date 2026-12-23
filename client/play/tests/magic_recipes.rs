//! 魔法生存配方可达：从非魔法配方拿得到的东西出发，每件魔法产物都做得出来。
#![cfg(feature = "factory")]

use std::collections::BTreeSet;

/// 配方表：`crates/mw-packs/data/magic_recipes.json`。
const MAGIC: &str = include_str!("../../../crates/mw-packs/data/magic_recipes.json");

#[test]
fn every_magic_product_is_reachable() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let ids: Vec<&str> = MAGIC
        .split("\"id\": \"")
        .skip(1)
        .filter_map(|part| part.split('"').next())
        .collect();
    assert!(ids.len() > 25, "配方表解析出 {} 条", ids.len());
    let ours: Vec<_> = ids.iter().map(|i| recipes.get(i).expect(i)).collect();
    // 起点：不由这张表产出的原料。
    let made: BTreeSet<mw_items::ItemId> = ours.iter().map(|r| r.output.item).collect();
    let mut have: BTreeSet<mw_items::ItemId> = BTreeSet::new();
    for r in &ours {
        for s in r.ingredients() {
            if !made.contains(&s.item) {
                let key = &items.get(s.item).key;
                assert!(
                    !recipes.makers(s.item).is_empty() || is_raw(key),
                    "{key} 没有来源"
                );
                have.insert(s.item);
            }
        }
    }
    loop {
        let before = have.len();
        for r in &ours {
            if r.ingredients().iter().all(|s| have.contains(&s.item)) {
                have.insert(r.output.item);
            }
        }
        if have.len() == before {
            break;
        }
    }
    let stuck: Vec<_> = ids
        .iter()
        .zip(&ours)
        .filter(|(_, r)| !have.contains(&r.output.item))
        .map(|(i, _)| *i)
        .collect();
    assert!(stuck.is_empty(), "{stuck:?}");
}

/// 直接采来的原料；药草精由蒸馏器站点产出，不在配方表里。
fn is_raw(key: &str) -> bool {
    [
        "stone",
        "glass",
        "coal",
        "fiber",
        "grass",
        "quartz",
        "plank",
        "log",
        "herb_extract",
    ]
    .contains(&key)
}
