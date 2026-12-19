//! 工具耐久损耗、不合并与存档往返测试。

use mw_items::{Inventory, ItemRegistry, ItemStack, PlayerInv, TOOL_WEAR_KEY};

fn registry() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{
            "items": [
                {"key": "dirt", "name": "泥土", "category": "block", "max_stack": 64},
                {
                    "key": "test_pick",
                    "name": "测试镐",
                    "category": "tool",
                    "max_stack": 1,
                    "tool": {"kind": "pickaxe", "tier": 1, "speed_pct": 200, "max_durability": 5}
                }
            ]
        }"#,
    )
    .unwrap()
}

#[test]
fn wear_starts_at_zero_increments_and_breaks_at_max() {
    let reg = registry();
    let pick = reg.id("test_pick").unwrap();
    let dirt = reg.id("dirt").unwrap();
    let fresh = ItemStack::new(pick, 1);

    assert_eq!(reg.tool_wear(fresh), 0);
    assert_eq!(reg.tool_durability(fresh), Some((5, 5)));
    assert_eq!(reg.tool_durability(ItemStack::new(dirt, 3)), None);
    assert_eq!(
        reg.damage_tool(ItemStack::new(dirt, 3), 10),
        Some(ItemStack::new(dirt, 3))
    );

    let unchanged = reg.damage_tool(fresh, 0).unwrap();
    assert_eq!(unchanged.data, None);
    assert_eq!(reg.tool_wear(unchanged), 0);

    let worn1 = reg.damage_tool(fresh, 1).unwrap();
    assert_eq!(reg.tool_wear(worn1), 1);
    assert_eq!(reg.tool_durability(worn1), Some((4, 5)));
    assert_eq!(
        reg.entry(worn1, TOOL_WEAR_KEY),
        Some(1u32.to_le_bytes().to_vec())
    );

    let worn4 = reg.damage_tool(worn1, 3).unwrap();
    assert_eq!(reg.tool_wear(worn4), 4);
    assert_eq!(reg.tool_durability(worn4), Some((1, 5)));

    assert_eq!(reg.damage_tool(worn4, 1), None);
    assert_eq!(reg.damage_tool(fresh, 100), None);
}

#[test]
fn damaged_tool_never_merges_with_fresh_or_differently_worn_tool() {
    let reg = registry();
    let pick = reg.id("test_pick").unwrap();
    let fresh = ItemStack::new(pick, 1);
    let worn1 = reg.damage_tool(fresh, 1).unwrap();
    let worn2 = reg.damage_tool(fresh, 2).unwrap();

    assert!(!fresh.same_kind(&worn1));
    assert!(!worn1.same_kind(&worn2));

    let mut inv = Inventory::new(3);
    assert!(inv.insert(&reg, fresh).is_none());
    assert!(inv.insert(&reg, worn1).is_none());
    assert!(inv.insert(&reg, worn2).is_none());
    assert_eq!(inv.get(0), Some(fresh));
    assert_eq!(inv.get(1), Some(worn1));
    assert_eq!(inv.get(2), Some(worn2));
    assert!(inv.insert(&reg, worn1).is_some());
}

#[test]
fn inventory_and_player_saves_preserve_exact_tool_durability() {
    let reg = registry();
    let pick = reg.id("test_pick").unwrap();
    let fresh = ItemStack::new(pick, 1);
    let worn = reg.damage_tool(fresh, 3).unwrap();

    let mut inv = Inventory::new(2);
    inv.set(0, Some(fresh));
    inv.set(1, Some(worn));
    let raw = mw_items::save::to_json(&reg, &inv);
    let loaded = mw_items::save::from_json(&reg, &raw).unwrap();
    assert_eq!(reg.tool_durability(loaded.get(0).unwrap()), Some((5, 5)));
    assert_eq!(reg.tool_durability(loaded.get(1).unwrap()), Some((2, 5)));

    let mut player = PlayerInv::new();
    player.sync(&reg);
    player.inv.set(0, Some(worn));
    player.inv.set(1, Some(fresh));
    let p_raw = mw_items::save::player_to_json(&reg, &player);
    let p_loaded = mw_items::save::player_from_json(&reg, &p_raw).unwrap();
    assert_eq!(
        reg.tool_durability(p_loaded.inv.get(0).unwrap()),
        Some((2, 5))
    );
    assert_eq!(
        reg.tool_durability(p_loaded.inv.get(1).unwrap()),
        Some((5, 5))
    );
    assert_ne!(
        p_loaded.inv.get(0).unwrap().data,
        p_loaded.inv.get(1).unwrap().data
    );
}
