//! 迁移前的默认表来自 3653bfa 的 crates/mw-items/data。
//! 两个夹具分别按当时 builtin 的顺序连接普通表和库网表的原始行，仅压缩空白。
//! 对照端走独立的单文件读取路径，不调用多包组装或分段插入。

mod legacy_support;

use legacy_support::{assert_nothing_lost, core_catalog, declared_items, recipe_signature};
use mw_content::default_items;
use mw_items::{ItemRegistry, RecipeRegistry};

#[test]
fn default_pack_retains_every_item_recipe_and_reverse_index() {
    let original = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let old_recipes =
        RecipeRegistry::from_json(&original, include_str!("fixtures/legacy-recipes.json")).unwrap();
    let (items, recipes) = default_items().unwrap();
    assert_eq!((original.len(), old_recipes.all().len()), (355, 247));
    assert_nothing_lost(&items, &recipes);
    for key in declared_items() {
        assert!(items.id(&key).is_some(), "登记过的 {key} 没有装进物品表");
    }
    // 底座、地区、机器、库网里冻结之后加的物品和配方。
    let (core_items, core_recipes) = core_catalog();
    let is_new_item = |k: &str| core_items.id(k).is_some() && original.id(k).is_none();
    let is_new_recipe = |id: &str| core_recipes.get(id).is_some() && old_recipes.get(id).is_none();
    let door_id = items.id("wooden_door").unwrap();
    assert_eq!(items.get(door_id).name, "木门");
    assert_eq!(items.get(door_id).max_stack, 16);
    let bed_id = items.id("bed").unwrap();
    assert_eq!(items.get(bed_id).name, "床");
    assert_eq!(items.get(bed_id).max_stack, 1);

    // 旧物品的先后次序不变；中间只会插进同在分片之前登记的新物品。
    let order: Vec<_> = items.ids().map(|id| items.get(id).key.as_str()).collect();
    let is_old = |k: &str| original.id(k).is_some();
    let kept: Vec<_> = order.iter().copied().filter(|k| is_old(k)).collect();
    let old_order: Vec<_> = original
        .ids()
        .map(|id| original.get(id).key.as_str())
        .collect();
    assert_eq!(kept, old_order);
    let end = order.iter().rposition(|k| is_old(k)).unwrap();
    for key in &order[..end] {
        assert!(is_old(key) || is_new_item(key), "{key} 插进了旧表");
    }

    for id in original.ids() {
        let old = original.get(id);
        let expected_id = items.id(&old.key).unwrap();
        let cur = items.get(expected_id);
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
        let makers: Vec<_> = recipes
            .makers(expected_id)
            .into_iter()
            // 后加的配方只是多一个来源。
            .filter(|r| !is_new_recipe(&r.id))
            // 分片配方（冶炼线、与旧表重复而改作别名的物品）只是给旧物品多一些来源，旧来源一条不少。
            .filter(|r| !r.id.starts_with("shardm_") && !r.id.starts_with("shard_"))
            .map(|r| recipe_signature(&items, r))
            .collect();
        let old_makers: Vec<_> = old_recipes
            .makers(id)
            .into_iter()
            .map(|r| recipe_signature(&original, r))
            .collect();
        assert_eq!(makers, old_makers, "产出 {}", old.key);
        let uses: Vec<_> = recipes
            .uses(expected_id)
            .into_iter()
            // 机器壳的暂定配方和后加的配方只是新增用途，旧物品的旧用途一项不少。
            .filter(|r| !r.id.starts_with("shardm_") && !is_new_recipe(&r.id))
            .map(|r| recipe_signature(&items, r))
            .collect();
        let old_uses: Vec<_> = old_recipes
            .uses(id)
            .into_iter()
            .map(|r| recipe_signature(&original, r))
            .collect();
        assert_eq!(uses, old_uses, "使用 {}", old.key);
        if old.key == "plank" {
            assert!(recipes
                .uses(expected_id)
                .iter()
                .any(|r| r.id == "wooden_door"));
        }
        if matches!(old.key.as_str(), "plank" | "fiber") {
            assert!(recipes.uses(expected_id).iter().any(|r| r.id == "bed"));
        }
        if matches!(old.key.as_str(), "charcoal" | "stick") {
            assert!(recipes
                .uses(expected_id)
                .iter()
                .any(|r| r.id == "torch_from_charcoal"));
        }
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
    let door_recipe = recipes.get("wooden_door").expect("wooden_door recipe");
    assert_eq!(door_recipe.station, "workbench");
    let bed_recipe = recipes.get("bed").expect("bed recipe");
    assert_eq!(bed_recipe.station, "workbench");
    let ct_recipe = recipes
        .get("torch_from_charcoal")
        .expect("torch_from_charcoal recipe");
    assert_eq!(ct_recipe.station, "hand");
    let cur_without_added: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| {
            !is_new_recipe(&r.id) && !r.id.starts_with("shard_") && !r.id.starts_with("shardm_")
        })
        .map(|r| recipe_signature(&items, r))
        .collect();
    let old_sigs: Vec<_> = old_recipes
        .all()
        .iter()
        .map(|r| recipe_signature(&original, r))
        .collect();
    assert_eq!(cur_without_added, old_sigs);
}
