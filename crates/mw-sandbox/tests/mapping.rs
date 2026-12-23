//! 方块与物品映射及显式无掉落规则的单元测试。

use mw_sandbox::mapping::{
    block_for_item, bonus_drop, clear_drop, drop_for_block, drop_rule_for_block, is_no_drop,
    is_shears_harvest, item_for_block, DropRule, RENAMED, SHEARS_HARVEST,
};

#[test]
fn every_biome_surface_drops_plain_soil() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    for i in items.ids() {
        let key = &items.get(i).key;
        if key.starts_with("biome_surface_") {
            let drop = drop_for_block(&items, &format!("base:{key}"));
            assert!(matches!(drop.as_deref(), Some("dirt" | "gravel")), "{key}");
        }
    }
}

#[test]
fn table_is_unambiguous() {
    // 同一个物品至多一行可放置，否则反向查找不唯一。
    for (i, (_, item, place)) in RENAMED.iter().enumerate() {
        if *place {
            assert!(RENAMED[i + 1..].iter().all(|(_, o, p)| !(*p && o == item)));
        }
    }
}

#[test]
fn items_resolve_through_builtin_registry() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    assert_eq!(item_for_block(&items, "base:no_such_block"), None);
    assert_eq!(drop_for_block(&items, "base:no_such_block"), None);
    assert_eq!(
        item_for_block(&items, "base:planks").as_deref(),
        Some("plank")
    );
    assert_eq!(
        item_for_block(&items, "base:stone").as_deref(),
        Some("stone")
    );
    assert_eq!(
        drop_for_block(&items, "base:stone").as_deref(),
        Some("cobble")
    );
    assert_eq!(
        drop_for_block(&items, "base:ore_coal").as_deref(),
        Some("coal")
    );
    assert_eq!(
        drop_for_block(&items, "base:ore_sulfur").as_deref(),
        Some("ore_sulfur")
    );
    assert_eq!(
        drop_for_block(&items, "base:reed").as_deref(),
        Some("fiber")
    );
}

#[test]
fn drop_rule_distinguishes_none_default_and_override() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    assert_eq!(
        drop_rule_for_block(&items, "base:dirt"),
        DropRule::Default("dirt".into())
    );
    assert_eq!(
        drop_rule_for_block(&items, "base:stone"),
        DropRule::Override("cobble".into())
    );
    assert_eq!(
        drop_rule_for_block(&items, mw_world::SNOW_LAYER),
        DropRule::None
    );
    assert_eq!(
        drop_rule_for_block(&items, "base:snow"),
        DropRule::Default("snow".into())
    );
}

/// 显式无掉落优先于同名物品回退，同时保留物品查找与放置查询能力。
#[test]
fn explicit_no_drop_overrides_same_name_item_fallback() {
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let extra = r#"{"items":[{"key":"snow_layer","name":"积雪","category":"block","max_stack":64,"color":1}]}"#;
    catalog.append(extra, r#"{"recipes":[]}"#).unwrap();
    let items = catalog.build().unwrap().0;
    let mut blocks = mw_world::Registry::new();
    blocks
        .register(mw_world::BlockDef::solid(mw_world::SNOW_LAYER, 0))
        .unwrap();
    assert!(is_no_drop(mw_world::SNOW_LAYER));
    assert_eq!(
        drop_rule_for_block(&items, mw_world::SNOW_LAYER),
        DropRule::None
    );
    assert_eq!(drop_for_block(&items, mw_world::SNOW_LAYER), None);
    assert_eq!(bonus_drop(&items, mw_world::SNOW_LAYER, [0, 0, 0]), None);
    assert_eq!(
        item_for_block(&items, mw_world::SNOW_LAYER).as_deref(),
        Some("snow_layer")
    );
    assert_eq!(
        block_for_item(&blocks, "snow_layer").as_deref(),
        Some(mw_world::SNOW_LAYER)
    );
}

#[test]
fn leaves_sometimes_drop_their_sapling_and_saplings_are_not_placeable() {
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let farm = r#"{"items":[{"key":"sapling_oak","name":"s","category":"material","max_stack":64,"color":1}]}"#;
    catalog.append(farm, r#"{"recipes":[]}"#).unwrap();
    let items = catalog.build().unwrap().0;
    let hits = (0..1600)
        .filter(|&x| bonus_drop(&items, "base:leaves", [x, 70, 3]).is_some())
        .count();
    assert!((60..140).contains(&hits), "约十六分之一，实际 {hits}");
    let mut blocks = mw_world::Registry::new();
    blocks
        .register(mw_world::BlockDef::solid("base:sapling_oak", 0))
        .unwrap();
    assert_eq!(block_for_item(&blocks, "sapling_oak"), None);
}

#[test]
fn a_fraction_of_grass_hides_the_first_seed() {
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let farm = r#"{"items":[{"key":"seed_wheat","name":"s","category":"material","max_stack":64,"color":1}]}"#;
    catalog.append(farm, r#"{"recipes":[]}"#).unwrap();
    let items = catalog.build().unwrap().0;
    let count = |block| {
        (0..1000)
            .filter(|&x| bonus_drop(&items, block, [x, 70, 3]).is_some())
            .count()
    };
    // 期望值按八分之一手推：一千格约 125 格，给统计波动留余量。
    assert!((90..160).contains(&count("base:grass_tuft")));
    assert!((90..160).contains(&count("base:tall_grass")));
    assert_eq!(count("base:stone"), 0);
    // 确定坐标对照：[6,70,3] 命中麦种，[0,70,3] 不命中，纤维均保留。
    for block in ["base:grass_tuft", "base:tall_grass"] {
        assert_eq!(clear_drop(&items, block), Some("fiber"));
        assert_eq!(bonus_drop(&items, block, [6, 70, 3]), Some("seed_wheat"));
        assert_eq!(bonus_drop(&items, block, [0, 70, 3]), None);
    }
    let bare = mw_sandbox::builtin().unwrap().0;
    assert_eq!(bonus_drop(&bare, "base:grass_tuft", [6, 70, 3]), None);
    assert_eq!(clear_drop(&bare, "base:grass_tuft"), Some("fiber"));
}

#[test]
fn shears_harvest_plants_have_bidirectional_mappings_and_species_saplings() {
    let mut catalog = mw_items::Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    let farm = r#"{"items":[
        {"key":"sapling_oak","name":"s","category":"material","max_stack":64,"color":1},
        {"key":"sapling_birch","name":"s","category":"material","max_stack":64,"color":1},
        {"key":"sapling_pine","name":"s","category":"material","max_stack":64,"color":1},
        {"key":"sapling_steam","name":"s","category":"material","max_stack":64,"color":1},
        {"key":"seed_wheat","name":"s","category":"material","max_stack":64,"color":1}
    ]}"#;
    catalog.append(farm, r#"{"recipes":[]}"#).unwrap();
    let items = catalog.build().unwrap().0;
    let mut blocks = mw_world::Registry::new();
    for block in SHEARS_HARVEST {
        blocks
            .register(mw_world::BlockDef::solid(block, 1))
            .unwrap();
        let expected_item = block.strip_prefix("base:").unwrap();
        assert_eq!(
            item_for_block(&items, block).as_deref(),
            Some(expected_item)
        );
        assert_eq!(
            block_for_item(&blocks, expected_item).as_deref(),
            Some(block)
        );
        assert_eq!(
            drop_rule_for_block(&items, block),
            DropRule::SpecialTool {
                tool: mw_world::ToolKind::Shears,
                item: expected_item.into(),
            }
        );
        assert_eq!(drop_for_block(&items, block), None);
    }
    assert!(!is_shears_harvest("base:grass"));
    assert!(!is_shears_harvest("base:leaf_vine"));
    assert_eq!(
        bonus_drop(&items, "base:leaves", [16, 70, 3]),
        Some("sapling_oak")
    );
    assert_eq!(bonus_drop(&items, "base:leaves", [0, 70, 3]), None);
    for (leaf, sapling) in [
        ("base:leaves_violet", "sapling_oak"),
        ("base:leaves_rain", "sapling_oak"),
        ("base:leaves_birch", "sapling_birch"),
        ("base:leaves_golden", "sapling_birch"),
        ("base:leaves_pine", "sapling_pine"),
        ("base:leaves_redwood", "sapling_pine"),
        ("base:leaves_steam", "sapling_steam"),
    ] {
        assert_eq!(
            bonus_drop(&items, leaf, [16, 70, 3]),
            Some(sapling),
            "{leaf}"
        );
        assert_eq!(bonus_drop(&items, leaf, [0, 70, 3]), None, "{leaf}");
    }
}
