//! 背包整理玩法验收：读分片，驱动 `tools_inventory_sorting` 公开接口。
//! 期望值由说明列手工推导。

use mw_items::tools_inventory_sorting::*;
use mw_items::{Cursor, Inventory, ItemRegistry, ItemStack};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"stone","name":"Stone","category":"material"},
            {"key":"dirt","name":"Dirt","category":"material"},
            {"key":"pack_cloth","name":"Cloth Pack","category":"tool","max_stack":1},
            {"key":"map_chart","name":"Map","category":"tool","max_stack":1}
        ]}"#,
    )
    .unwrap()
}

fn st(r: &ItemRegistry, k: &str, n: u32) -> Option<ItemStack> {
    Some(ItemStack::new(r.id(k).unwrap(), n))
}

fn ids(v: &Value) -> BTreeSet<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let shard: Value = serde_json::from_str(
        &std::fs::read_to_string(format!("{ROOT}/shards/tools-inventory-sorting/shard.json"))
            .unwrap(),
    )
    .unwrap();
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-inventory-sorting"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let entries = &shard["entries"];
    assert_eq!(ids(entries), want);
    assert_eq!(want.len(), 6);
    let get = |id: &str| {
        entries
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .unwrap()["fields"]
            .clone()
    };
    assert_eq!(get("base:ui_quick_stack")["radius"], QUICK_STACK_RADIUS);
    assert_eq!(get("base:ui_worktable_helper")["rotate"], false);
    assert_eq!(
        get("base:ui_worktable_helper")["buttons"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn middle_sort_skips_locked_slot() {
    let r = reg();
    let mut inv = Inventory::new(4);
    inv.set(0, st(&r, "stone", 5));
    inv.set(1, st(&r, "dirt", 3));
    inv.set(3, st(&r, "stone", 7));
    middle_sort(&r, &mut inv, 0..4, &[0]);
    assert_eq!(inv.get(0), st(&r, "stone", 5), "已锁格原样");
    // 其余格（1、2、3）里：石 7 与土 3，按标识排序土在前。
    assert_eq!(inv.get(1), st(&r, "dirt", 3));
    assert_eq!(inv.get(2), st(&r, "stone", 7));
    assert_eq!(inv.get(3), None);
}

#[test]
fn drag_splits_evenly_or_one_each_and_skips_locked() {
    let r = reg();
    let mut inv = Inventory::new(4);
    let mut cur = Cursor(st(&r, "stone", 10));
    drag_place(&r, &mut inv, &[0, 1, 2], &mut cur, false, &[1]);
    // 两个可放格各 10/2=5。
    assert_eq!(inv.get(0), st(&r, "stone", 5));
    assert_eq!(inv.get(1), None);
    assert_eq!(inv.get(2), st(&r, "stone", 5));
    assert_eq!(cur.0, None);
    let mut cur = Cursor(st(&r, "dirt", 4));
    drag_place(&r, &mut inv, &[1, 3], &mut cur, true, &[1]);
    assert_eq!(inv.get(3), st(&r, "dirt", 1));
    assert_eq!(cur.0, st(&r, "dirt", 3));
}

#[test]
fn shift_double_click_moves_all_same_kind_except_locked() {
    let r = reg();
    let mut from = Inventory::new(5);
    from.set(0, st(&r, "stone", 3));
    from.set(1, st(&r, "dirt", 2));
    from.set(2, st(&r, "stone", 4));
    from.set(4, st(&r, "stone", 6));
    let mut to = Inventory::new(2);
    let moved = transfer_same_kind(&r, &mut from, 0, &mut to, 0..2, &[2]);
    assert_eq!(moved, 9, "3 + 6，已锁的 4 不动");
    assert_eq!(to.get(0), st(&r, "stone", 9));
    assert_eq!(from.get(2), st(&r, "stone", 4));
    assert_eq!(from.get(1), st(&r, "dirt", 2));
}

#[test]
fn worktable_spread_and_clear() {
    let r = reg();
    let mut t = Inventory::new(9);
    t.set(0, st(&r, "stone", 10));
    t.set(4, st(&r, "stone", 1));
    t.set(8, st(&r, "dirt", 5));
    let back = spread_evenly(&r, &mut t, &[0, 1, 4]);
    // 11 件三格：4、4、3，余数先给靠前的格。
    assert_eq!(back, None);
    assert_eq!(t.get(0), st(&r, "stone", 4));
    assert_eq!(t.get(1), st(&r, "stone", 4));
    assert_eq!(t.get(4), st(&r, "stone", 3));
    assert_eq!(t.get(8), st(&r, "dirt", 5), "范围外不动");

    let mut inv = Inventory::new(3);
    inv.set(0, st(&r, "stone", 60));
    let left = clear_table(&r, &mut t, &mut inv, &[1]);
    // 石 11：第 0 格补到 64（4 件），其余 7 件进格 2；格 1 已锁。土 5 无处可放。
    assert_eq!(inv.get(0), st(&r, "stone", 64));
    assert_eq!(inv.get(1), None);
    assert_eq!(inv.get(2), st(&r, "stone", 7));
    assert_eq!(left, 5);
    assert_eq!(t.get(8), st(&r, "dirt", 5));
    assert_eq!(t.get(0), None);
}

#[test]
fn right_click_opens_panel_from_table() {
    let r = reg();
    let table = [("pack_cloth", Panel::Pack), ("map_chart", Panel::Map)];
    assert_eq!(
        use_in_inventory(&r, st(&r, "pack_cloth", 1), &table),
        Some(Panel::Pack)
    );
    assert_eq!(
        use_in_inventory(&r, st(&r, "map_chart", 1), &table),
        Some(Panel::Map)
    );
    assert_eq!(use_in_inventory(&r, st(&r, "stone", 1), &table), None);
    assert_eq!(use_in_inventory(&r, None, &table), None);
}

#[test]
fn quick_stack_only_existing_kinds_nearby_unlocked() {
    let r = reg();
    let mut inv = Inventory::new(4);
    inv.set(0, st(&r, "stone", 5));
    inv.set(1, st(&r, "stone", 2));
    inv.set(2, st(&r, "dirt", 3));
    let mut near = Inventory::new(2);
    near.set(0, st(&r, "stone", 10));
    let mut far = Inventory::new(2);
    far.set(0, st(&r, "dirt", 1));
    let mut boxes = [
        Nearby {
            pos: (16, 0, 0),
            inv: near,
        },
        Nearby {
            pos: (17, 0, 0),
            inv: far,
        },
    ];
    let moved = quick_stack(&r, &mut inv, 0..4, &[1], (0, 0, 0), &mut boxes);
    // 距离 16 在范围内，17 在范围外；格 1 已锁；土的容器太远。
    assert_eq!(moved, 5);
    assert_eq!(boxes[0].inv.get(0), st(&r, "stone", 15));
    assert_eq!(inv.get(0), None);
    assert_eq!(inv.get(1), st(&r, "stone", 2));
    assert_eq!(inv.get(2), st(&r, "dirt", 3));
    assert_eq!(boxes[1].inv.get(0), st(&r, "dirt", 1));
}

#[test]
fn quick_stack_leaves_overflow_in_pack() {
    let r = reg();
    let mut inv = Inventory::new(1);
    inv.set(0, st(&r, "stone", 10));
    let mut c = Inventory::new(1);
    c.set(0, st(&r, "stone", 60));
    let mut boxes = [Nearby {
        pos: (0, 0, 0),
        inv: c,
    }];
    assert_eq!(
        quick_stack(&r, &mut inv, 0..1, &[], (0, 0, 0), &mut boxes),
        4
    );
    assert_eq!(inv.get(0), st(&r, "stone", 6));
}

#[test]
fn lock_toggle_and_save_round_trip() {
    let mut l = Vec::new();
    toggle_lock(&mut l, 5, 36);
    toggle_lock(&mut l, 2, 36);
    toggle_lock(&mut l, 40, 36);
    assert_eq!(l, vec![2, 5]);
    toggle_lock(&mut l, 5, 36);
    assert_eq!(l, vec![2]);
    toggle_lock(&mut l, 9, 36);
    let text = locks_to_json(&l);
    assert_eq!(text, "[2,9]");
    assert_eq!(locks_from_json(&text, 36), vec![2, 9]);
    assert_eq!(locks_from_json("[2,9,50,2]", 36), vec![2, 9]);
    assert!(locks_from_json("bad", 36).is_empty());
}

#[test]
fn search_by_name_key_or_tag() {
    let r = reg();
    let mut inv = Inventory::new(4);
    inv.set(0, st(&r, "stone", 1));
    inv.set(1, st(&r, "pack_cloth", 1));
    inv.set(3, st(&r, "map_chart", 1));
    let pack = r.id("pack_cloth").unwrap();
    let tags = move |i| {
        if i == pack {
            vec!["Wearable".to_string()]
        } else {
            Vec::new()
        }
    };
    assert_eq!(search(&r, &inv, "ston", &tags), vec![0]);
    assert_eq!(search(&r, &inv, "PACK", &tags), vec![1]);
    assert_eq!(search(&r, &inv, "wearable", &tags), vec![1]);
    assert_eq!(search(&r, &inv, "map", &tags), vec![3]);
    assert!(search(&r, &inv, "  ", &tags).is_empty());
}
