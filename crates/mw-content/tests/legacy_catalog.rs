//! 迁移前的默认表来自 3653bfa 的 crates/mw-items/data。
//! 两个夹具分别按当时 builtin 的顺序连接普通表和库网表的原始行，仅压缩空白。
//! 对照端走独立的单文件读取路径，不调用多包组装或分段插入。

use mw_content::default_items;
use mw_items::{Catalog, ItemRegistry, RecipeRegistry};

#[test]
fn default_pack_retains_every_item_recipe_and_reverse_index() {
    let original = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let old_recipes =
        RecipeRegistry::from_json(&original, include_str!("fixtures/legacy-recipes.json")).unwrap();
    let (items, recipes) = default_items().unwrap();
    assert_eq!((original.len(), old_recipes.all().len()), (354, 261));
    assert_eq!(items.len(), original.len());
    for id in original.ids() {
        let old = original.get(id);
        assert_eq!(items.id(&old.key), Some(id), "{}", old.key);
        let cur = items.get(id);
        let is_pick = matches!(
            old.key.as_str(),
            "wooden_pick" | "copper_pick" | "iron_pick"
        );
        if is_pick {
            assert!(old.tool.is_none());
            assert!(cur.tool.is_some(), "{}", old.key);
            let mut stripped = cur.clone();
            stripped.tool = None;
            assert_eq!(&stripped, old, "物品 {id:?}");
        } else {
            assert_eq!(cur, old, "物品 {id:?}");
        }
        assert_eq!(
            recipes.makers(id),
            old_recipes.makers(id),
            "产出 {}",
            old.key
        );
        assert_eq!(recipes.uses(id), old_recipes.uses(id), "使用 {}", old.key);
    }
    let wood = items.get(items.id("wooden_pick").unwrap()).tool.unwrap();
    let copper = items.get(items.id("copper_pick").unwrap()).tool.unwrap();
    let iron = items.get(items.id("iron_pick").unwrap()).tool.unwrap();
    assert!(wood.tier < copper.tier && copper.tier < iron.tier);
    assert!(wood.speed_pct < copper.speed_pct && copper.speed_pct < iron.speed_pct);
    assert_eq!((wood.tier, copper.tier, iron.tier), (1, 2, 3));
    assert_eq!(
        (wood.speed_pct, copper.speed_pct, iron.speed_pct),
        (200, 350, 550)
    );
    assert_eq!(recipes.all().len(), old_recipes.all().len());
    for (index, old) in old_recipes.all().iter().enumerate() {
        assert_eq!(&recipes.all()[index], old, "配方 {index}");
        assert_eq!(recipes.get(&old.id), Some(old));
    }
}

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
    // 装配另一个世界不能污染已存在的沙盒。
    assert_eq!(items.len(), 87);
    assert_eq!(recipes.all().len(), 23);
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
    assert_eq!(back.slots(), inv.slots());
    assert!(save::from_json(&base, &saved).is_err());
}
