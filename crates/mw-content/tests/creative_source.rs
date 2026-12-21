//! 创造电源不可合成：没有任何合成或机器配方产出它，只能从创造物品栏取得。

use mw_content::default_items;

#[test]
fn nothing_crafts_the_creative_source() {
    let (items, recipes) = default_items().unwrap();
    let Some(id) = items
        .id("base:creative_source")
        .or_else(|| items.id("creative_source"))
    else {
        // 物品表里没有它：自然不可合成。
        return;
    };
    assert!(recipes.makers(id).is_empty());
}
