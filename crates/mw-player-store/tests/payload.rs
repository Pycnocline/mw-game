//! 跨表读回完整物品，保证数量限制按各自背包算。

mod common;

use common::{player, World};
use mw_items::{DataId, Inventory, ItemId, ItemRegistry, ItemStack};
use mw_player_store::{Mode, PlayerError};

fn items(reverse: bool) -> ItemRegistry {
    let mut defs = [
        r#"{"key":"stone","name":"石","category":"material","max_stack":16}"#,
        r#"{"key":"tool","name":"镐","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":1,"speed_pct":120,"max_durability":60}}"#,
        r#"{"key":"core","name":"增容核","category":"other","max_stack":1,"expand":{"kind":"core","factor":2}}"#,
        r#"{"key":"bag","name":"收纳包","category":"other","max_stack":1,"expand":{"kind":"pack","slots":2}}"#,
        r#"{"key":"strap","name":"背带","category":"other","max_stack":1,"expand":{"kind":"strap","slots":3}}"#,
    ];
    if reverse {
        defs.reverse();
    }
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, defs.join(","))).unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), count)
}

#[test]
fn full_data_and_two_inventories_survive_registry_reordering() {
    let dir = World::create("roundtrip");
    let old = items(false);
    let mut state = player(5, 99);
    state.mode = Mode::Creative;
    state.health = 0;
    state
        .survival
        .upgrades
        .set(0, Some(stack(&old, "strap", 1)));
    state.survival.upgrades.set(3, Some(stack(&old, "core", 1)));
    state.survival.back.set(0, Some(stack(&old, "bag", 1)));
    state.survival.inv = Inventory::new(39);
    state.survival.pack = Inventory::new(2);
    state.survival.inv.set(38, Some(stack(&old, "stone", 32)));
    let worn = old.damage_tool(stack(&old, "tool", 1), 7).unwrap();
    let named = old.with_entry(worn, "custom", Some(vec![0, 255, 1, 128]));
    let tool = old.with_entry(named, "empty", Some(vec![]));
    state.survival.off.set(0, Some(tool));
    state.survival.pack.set(1, Some(worn));
    state.survival.locked = vec![38, 2];
    state.creative.selected = 4;
    state.creative.cursor.0 = Some(stack(&old, "stone", 8));
    state.creative.inv.set(4, Some(stack(&old, "tool", 1)));
    dir.save(&old, &[state.clone()]).unwrap();
    assert_eq!(dir.load(&old, 5).unwrap(), Some(state));
    assert_eq!(old.stack_factor(), 1);

    let new = items(true);
    new.with_entry(stack(&new, "tool", 1), "other", Some(vec![2]));
    new.set_stack_factor(3);
    let loaded = dir.load(&new, 5).unwrap().unwrap();
    let hand = loaded.survival.off_held().unwrap();
    assert_eq!(hand.item, new.id("tool").unwrap());
    assert_ne!(hand.item, tool.item);
    assert_eq!(new.tool_durability(hand), Some((53, 60)));
    assert_eq!(new.entry(hand, "custom"), Some(vec![0, 255, 1, 128]));
    assert_eq!(new.entry(hand, "empty"), Some(vec![]));
    assert_eq!(loaded.survival.inv.get(38), Some(stack(&new, "stone", 32)));
    assert_eq!(new.tool_wear(loaded.survival.pack.get(1).unwrap()), 7);
    assert_eq!(loaded.creative.cursor.held(), Some(stack(&new, "stone", 8)));
    assert_eq!(loaded.creative.held(), Some(stack(&new, "tool", 1)));
    assert_eq!(new.stack_factor(), 3);
    // 缺少物品定义不能按空槽继续，也不能覆盖已存快照。
    assert!(dir.load(&ItemRegistry::default(), 5).is_err());
    assert!(dir
        .save(&ItemRegistry::default(), &[player(5, 100)])
        .is_err());
    assert_eq!(dir.load(&new, 5).unwrap(), Some(loaded));
}

#[test]
fn rejects_invalid_authoritative_payload_without_publishing_a_partial_batch() {
    let dir = World::create("invalid");
    let reg = items(false);
    reg.set_stack_factor(4);
    let base = player(2, 1);
    let mut bad = Vec::new();
    let mut add = |f: fn(&mut mw_player_store::PlayerState)| {
        let mut state = base.clone();
        f(&mut state);
        bad.push(state);
    };
    add(|s| s.position[1] = f64::NAN);
    add(|s| s.yaw = f32::INFINITY);
    add(|s| s.pitch = 3.0);
    add(|s| s.respawn.as_mut().unwrap().position[0] = f64::MAX);
    add(|s| s.diet = vec![0; 65537]);
    add(|s| s.survival.locked = vec![2, 2]);
    add(|s| s.survival.locked = vec![36]);
    add(|s| s.creative.selected = 9);
    add(|s| s.creative.inv = Inventory::new(1025));
    add(|s| s.creative.pack = Inventory::new(4));
    add(|s| s.creative.off = Inventory::new(0));
    add(|s| s.survival.cursor.0 = Some(ItemStack::new(ItemId(u32::MAX), 1)));
    add(|s| s.survival.cursor.0 = Some(ItemStack::new(ItemId(0), 0)));
    add(|s| {
        s.survival.cursor.0 = Some(ItemStack {
            item: ItemId(0),
            count: 1,
            data: Some(DataId(u32::MAX)),
        })
    });
    add(|s| {
        s.survival
            .upgrades
            .set(0, Some(ItemStack::new(ItemId(0), 1)))
    });
    let mut expanded = base.clone();
    expanded
        .survival
        .upgrades
        .set(3, Some(stack(&reg, "core", 1)));
    expanded.creative.inv.set(0, Some(stack(&reg, "stone", 17)));
    bad.push(expanded);
    let mut oversized = base;
    oversized.creative.cursor.0 = Some(reg.with_entry(
        stack(&reg, "stone", 1),
        "extra",
        Some(vec![0; 4 * 1024 * 1024]),
    ));
    bad.push(oversized);
    for state in bad {
        assert!(matches!(
            dir.save(&reg, &[player(1, 1), state]),
            Err(PlayerError::Invalid(_))
        ));
        assert_eq!(dir.open().generation(), Some(1));
        assert_eq!(dir.load(&reg, 1).unwrap(), None);
    }
}
