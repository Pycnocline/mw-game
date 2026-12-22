//! 物品命名规则：内部键不带 `item_` 前缀，不同物品不能显示成同一个名字。
//! 玩家靠这两样认物品和输指令，新增内容撞名时改名，重复的物品合成一个。

use std::collections::BTreeMap;

#[test]
fn keys_have_no_item_prefix_and_display_names_are_unique() {
    let (items, _) = mw_play::default_items().unwrap();
    let mut names: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for id in items.ids() {
        let def = items.get(id);
        assert!(
            !def.key.starts_with("item_"),
            "物品键不要带 item_ 前缀：{}",
            def.key
        );
        let name = mw_play::i18n::item_name(&def.key, &def.name);
        names.entry(name).or_default().push(&def.key);
    }
    let clashes: Vec<_> = names
        .into_iter()
        .filter(|(_, keys)| keys.len() > 1)
        .collect();
    assert!(clashes.is_empty(), "这些物品显示同一个名字：{clashes:?}");
}
