//! 通用装配接口的顺序、解析和失败边界。

use mw_items::{Catalog, ItemId, ItemStack};

const NO_ITEMS: &str = r#"{"items":[]}"#;
const NO_RECIPES: &str = r#"{"recipes":[]}"#;
const PAIR: &str = r#"{"items":[
    {"key":"a","name":"甲","category":"material"},
    {"key":"b","name":"乙","category":"tool"}
]}"#;
const EXTRA: &str = r#"{"items":[{"key":"c","name":"丙","category":"other"}]}"#;
const SAMPLE: &str = r#"{"recipes":[
    {"id":"first","output":{"item":"b"},"shapeless":["a","c"]}
]}"#;

#[test]
fn empty_catalog_and_noop_append_produce_empty_registries() {
    for append in [false, true] {
        let mut catalog = Catalog::default();
        if append {
            catalog.append(NO_ITEMS, NO_RECIPES).unwrap();
        }
        let (items, recipes) = catalog.build().unwrap();
        assert!(items.is_empty());
        assert!(recipes.all().is_empty());
    }
}

#[test]
fn references_resolve_across_parts_in_either_direction() {
    let mut catalog = Catalog::default();
    catalog.append(PAIR, SAMPLE).unwrap();
    catalog
        .append(
            EXTRA,
            r#"{"recipes":[
        {"id":"second","output":{"item":"c"},"shapeless":["a"]}
    ]}"#,
        )
        .unwrap();
    let (items, recipes) = catalog.build().unwrap();
    assert_eq!(items.id("c"), Some(ItemId(2)));
    let first = recipes.get("first").unwrap();
    assert_eq!(first.output, ItemStack::new(ItemId(1), 1));
    assert_eq!(recipes.uses(ItemId(2)), vec![first]);
    assert_eq!(recipes.makers(ItemId(1)), vec![first]);
    assert_eq!(
        recipes.uses(ItemId(0)),
        recipes.all().iter().collect::<Vec<_>>()
    );
}

#[test]
fn ordered_segments_preserve_both_lists_and_rebuild_lookups() {
    let mut catalog = Catalog::default();
    catalog.append(PAIR, SAMPLE).unwrap();
    catalog
        .append(
            r#"{"items":[
            {"key":"x","name":"X","category":"tool"},
            {"key":"c","name":"C","category":"tool"},
            {"key":"y","name":"Y","category":"tool"},
            {"key":"z","name":"Z","category":"tool"}
        ],"insert_before":[{"through":"x","before":"a"},{"through":"y","before":"b"}]}"#,
            r#"{"recipes":[
            {"id":"other","output":{"item":"b"},"shapeless":["x"]},
            {"id":"last","output":{"item":"z"},"shapeless":["y"]}
        ],"insert_before":[{"through":"other","before":"first"}]}"#,
        )
        .unwrap();

    let (items, recipes) = catalog.build().unwrap();
    let keys: Vec<_> = items.ids().map(|i| items.get(i).key.as_str()).collect();
    assert_eq!(keys, ["x", "a", "c", "y", "b", "z"]);
    assert_eq!(recipes.all()[2].id, "last");
    let makers = recipes.makers(ItemId(4));
    assert_eq!(makers[0].id, "other");
    assert_eq!(makers[1].id, "first");
    assert_eq!(recipes.uses(ItemId(2)), vec![makers[1]]);
}

#[test]
fn rejecting_either_file_never_publishes_the_other() {
    let mut catalog = Catalog::default();
    catalog.append(PAIR, NO_RECIPES).unwrap();
    assert!(catalog.append(PAIR, SAMPLE).is_err());
    assert!(catalog.append(EXTRA, "{}").is_err());
    catalog.append(EXTRA, SAMPLE).unwrap();
    assert!(catalog.append(NO_ITEMS, SAMPLE).is_err());
    let (items, recipes) = catalog.build().unwrap();
    assert_eq!((items.len(), recipes.all().len()), (3, 1));
}

#[test]
fn invalid_or_reversed_segments_are_rejected_without_changes() {
    let mut catalog = Catalog::default();
    catalog.append(PAIR, NO_RECIPES).unwrap();
    let unknown = r#"{"recipes":[],"insert_before":[{"through":"x","before":"missing"}]}"#;
    assert!(catalog.append(EXTRA, unknown).is_err());
    let reversed = r#"{"items":[
        {"key":"c","name":"丙","category":"tool"},
        {"key":"d","name":"丁","category":"tool"}
    ],"insert_before":[{"through":"c","before":"b"},{"through":"d","before":"a"}]}"#;
    assert!(catalog.append(reversed, SAMPLE).is_err());
    let missing = reversed.replace(r#""through":"c""#, r#""through":"x""#);
    assert!(catalog.append(&missing, SAMPLE).is_err());
    let (items, recipes) = catalog.build().unwrap();
    assert_eq!((items.len(), recipes.all().len()), (2, 0));
}

#[test]
fn build_rejects_bad_stack_limits_missing_names_and_invalid_shapes() {
    let failed = |items: &str, recipes: &str| {
        let mut catalog = Catalog::default();
        catalog.append(items, recipes).unwrap();
        catalog.build().is_err()
    };
    assert!(failed(PAIR, SAMPLE));
    assert!(failed(
        &PAIR.replace(r#""key":"a""#, r#""key":"a","max_stack":0"#),
        NO_RECIPES,
    ));
    assert!(failed(
        PAIR,
        r#"{"recipes":[{"id":"bad","output":{"item":"a"},"shape":["X"]}]}"#,
    ));
}

#[test]
fn standalone_loaders_do_not_silently_discard_order_constraints() {
    let segmented = |json: &str| {
        json.replacen(
            '{',
            r#"{"insert_before":[{"through":"a","before":"b"}],"#,
            1,
        )
    };
    assert!(mw_items::ItemRegistry::from_json(&segmented(PAIR)).is_err());
    let mut catalog = Catalog::default();
    catalog.append(PAIR, SAMPLE).unwrap();
    catalog.append(EXTRA, NO_RECIPES).unwrap();
    let (items, mut recipes) = catalog.build().unwrap();
    assert!(mw_items::RecipeRegistry::from_json(&items, &segmented(SAMPLE)).is_err());
    let first = recipes.get("first").unwrap().clone();
    assert!(recipes.add(first.clone()).is_err());
    assert_eq!(recipes.get("first"), Some(&first));
    assert_eq!(recipes.makers(ItemId(1)), [&first]);
}

#[test]
fn a_dropped_recipe_id_can_be_used_again() {
    let none = r#"{"items":[]}"#;
    let again = r#"{"recipes":[{"id":"first","output":{"item":"a"},"shapeless":["b"]}]}"#;
    let mut catalog = Catalog::default();
    catalog.append(PAIR, SAMPLE).unwrap();
    assert!(catalog.append(none, again).is_err(), "还在用的标识");
    assert!(catalog.drop_recipe("first"));
    assert!(!catalog.drop_recipe("first"));
    catalog.append(none, again).expect("去掉以后可以再用");
    let (_, recipes) = catalog.build().unwrap();
    assert_eq!(recipes.all().len(), 1);
}
