//! 控制器和控制线缆在试玩世界里能合成。

#[test]
fn controller_and_cable_have_recipes() {
    let (items, recipes) = mw_content::default_items().unwrap();
    for key in ["controller", "control_cable"] {
        let id = items.id(key).unwrap();
        assert!(!recipes.makers(id).is_empty(), "{key} 没有配方");
    }
}
