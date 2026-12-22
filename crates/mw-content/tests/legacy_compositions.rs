//! 只装沙盒、另加机器或地区时各自登记哪些物品，以及旧背包按键值读进不同组合。

mod legacy_support;

use std::collections::BTreeSet;

use legacy_support::{base_items, base_recipes};
use mw_content::default_items;
use mw_items::{Catalog, ItemRegistry};

#[test]
fn bare_sandbox_and_extensions_do_not_cross_register() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    assert!(items.id("workbench").is_some());
    assert!(recipes.get("plank_from_log").is_some());
    for key in [
        "wire",
        "press",
        "pipe",
        "vault_term",
        "ruin_brick",
        "bulk_core",
    ] {
        assert!(items.id(key).is_none(), "{key}");
    }
    assert!(recipes
        .all()
        .iter()
        .all(|r| matches!(r.station.as_str(), "hand" | "workbench" | "furnace")));
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_machine::append_items(&mut catalog).unwrap();
    let (factory, _) = catalog.build().unwrap();
    assert!(factory.id("press").is_some());
    assert!(factory.id("vault_term").is_none());
    assert!(factory.id("ruin_brick").is_none());

    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_content::append_region_items(&mut catalog).unwrap();
    let (regions, _) = catalog.build().unwrap();
    assert!(regions.id("ruin_brick").is_some());
    assert!(regions.id("press").is_none());
    assert!(regions.id("vault_term").is_none());
    // 装配另一个世界不能污染已存在的沙盒：物品与配方正好是主题文件里的那些。
    let keys: BTreeSet<_> = items.ids().map(|id| items.get(id).key.clone()).collect();
    assert_eq!(keys, base_items());
    assert_eq!(items.len(), keys.len());
    let ids: BTreeSet<_> = recipes.all().iter().map(|r| r.id.clone()).collect();
    assert_eq!(ids, base_recipes());
    assert_eq!(recipes.all().len(), ids.len());
}

#[test]
fn old_saved_inventory_uses_keys_across_different_compositions() {
    use mw_items::{save, Inventory, ItemStack};
    let old = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let (base, _) = mw_sandbox::builtin().unwrap();
    let (full, _) = default_items().unwrap();
    let mut inv = Inventory::new(2);
    inv.set(0, Some(ItemStack::new(old.id("dirt").unwrap(), 7)));
    let saved = save::to_json(&old, &inv);
    assert_ne!(base.id("dirt"), old.id("dirt"));
    for registry in [&base, &full] {
        let back = save::from_json(registry, &saved).unwrap();
        assert_eq!(back.count(registry.id("dirt").unwrap()), 7);
    }
    inv.set(1, Some(ItemStack::new(old.id("vault_term").unwrap(), 1)));
    let saved = save::to_json(&old, &inv);
    let back = save::from_json(&full, &saved).unwrap();
    assert_eq!(back.count(full.id("dirt").unwrap()), 7);
    assert_eq!(back.count(full.id("vault_term").unwrap()), 1);
    assert!(save::from_json(&base, &saved).is_err());
}
