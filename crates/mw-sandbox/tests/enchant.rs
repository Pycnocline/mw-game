//! 铭刻附魔新增设施、典籍书架与卷轴内容校验。

use mw_sandbox::builtin;
use mw_sandbox::enchant::{
    register_enchant_blocks, ARCHIVE_SHELF, DISENCHANT_BASIN, FUSION_FORGE, INSCRIPTION_TABLE,
};
use mw_world::{BlockRegistry, Registry};

#[test]
fn enchant_theme_appends_items_without_disturbing_prefix() {
    let (items, recipes) = builtin().unwrap();
    // 0..12 稳定前缀仍在最前面。
    let known: Vec<&str> = include_str!("known_items.txt").lines().collect();
    for (idx, key) in known.iter().take(12).enumerate() {
        assert_eq!(items.get(mw_items::ItemId(idx as u32)).key, *key);
    }

    // 6 件新增物品全部存在且位于末尾。
    let added = [
        "inscription_table",
        "fusion_forge",
        "disenchant_basin",
        "archive_shelf",
        "blank_scroll",
        "inscribed_scroll",
    ];
    let total = items.len();
    for (offset, key) in added.iter().enumerate() {
        let id = items.id(key).unwrap_or_else(|| panic!("missing {key}"));
        assert_eq!(id.0 as usize, total - added.len() + offset);
    }
    assert_eq!(
        items.get(items.id("inscribed_scroll").unwrap()).max_stack,
        1
    );

    // 5 条合成配方全部可用，铭文卷轴通过来源说明记录。
    for rid in [
        "inscription_table",
        "fusion_forge",
        "disenchant_basin",
        "archive_shelf",
        "blank_scroll",
    ] {
        assert!(
            recipes.all().iter().any(|r| r.id == rid),
            "missing recipe {rid}"
        );
    }
}

#[test]
fn enchant_blocks_register_cleanly() {
    let mut reg = Registry::new();
    let ids = register_enchant_blocks(&mut reg).unwrap();
    assert_eq!(ids.len(), 4);
    for (name, usable) in [
        (INSCRIPTION_TABLE, true),
        (FUSION_FORGE, true),
        (DISENCHANT_BASIN, true),
        (ARCHIVE_SHELF, false),
    ] {
        let id = reg.lookup(name).unwrap();
        let def = reg.def(id).unwrap();
        assert_eq!(def.usable, usable, "{name}");
    }
}
