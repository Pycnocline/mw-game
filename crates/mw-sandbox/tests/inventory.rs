//! 以沙盒物品验证背包、整理与存读档。

use mw_items::transfer::{click_left, click_right, collect_to_cursor, drag, quick_move_within};
use mw_items::{save, sort, Cursor, Inventory, ItemRegistry, ItemStack, PlayerInv};
use mw_sandbox::builtin;

fn reg() -> ItemRegistry {
    builtin().unwrap().0
}

fn stack(r: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(r.id(key).unwrap(), n)
}

#[test]
fn insert_fills_existing_then_empty_and_returns_rest() {
    let r = reg();
    let mut inv = Inventory::new(2);
    assert_eq!(inv.insert(&r, stack(&r, "log", 60)), None);
    assert_eq!(inv.insert(&r, stack(&r, "log", 10)), None);
    assert_eq!(inv.get(0).unwrap().count, 64);
    assert_eq!(inv.get(1).unwrap().count, 6);
    assert_eq!(
        inv.insert(&r, stack(&r, "log", 100)),
        Some(stack(&r, "log", 42))
    );
    assert_eq!(inv.count(r.id("log").unwrap()), 128);
}

#[test]
fn tools_do_not_stack() {
    let r = reg();
    let mut inv = Inventory::new(3);
    let pick = stack(&r, "iron_pick", 2);
    assert_eq!(inv.insert(&r, pick), None);
    assert_eq!(inv.get(0).unwrap().count, 1);
    assert_eq!(inv.get(1).unwrap().count, 1);
}

#[test]
fn remove_is_all_or_nothing() {
    let r = reg();
    let mut inv = Inventory::new(3);
    inv.insert(&r, stack(&r, "plank", 70));
    assert!(!inv.remove(r.id("plank").unwrap(), 71));
    assert_eq!(inv.count(r.id("plank").unwrap()), 70);
    assert!(inv.remove(r.id("plank").unwrap(), 66));
    assert_eq!(inv.count(r.id("plank").unwrap()), 4);
}

#[test]
fn click_left_pick_place_merge_swap() {
    let r = reg();
    let mut a = Some(stack(&r, "log", 60));
    let mut cur = Cursor::default();
    click_left(&r, &mut a, &mut cur);
    assert_eq!((a, cur.0), (None, Some(stack(&r, "log", 60))));
    let mut b = Some(stack(&r, "log", 10));
    click_left(&r, &mut b, &mut cur);
    assert_eq!(b, Some(stack(&r, "log", 64)));
    assert_eq!(cur.0, Some(stack(&r, "log", 6)));
    let mut c = Some(stack(&r, "stone", 5));
    click_left(&r, &mut c, &mut cur);
    assert_eq!(c, Some(stack(&r, "log", 6)));
    assert_eq!(cur.0, Some(stack(&r, "stone", 5)));
}

#[test]
fn click_right_splits_half_up_and_places_one() {
    let r = reg();
    let mut a = Some(stack(&r, "log", 5));
    let mut cur = Cursor::default();
    click_right(&r, &mut a, &mut cur);
    assert_eq!(
        (a, cur.0),
        (Some(stack(&r, "log", 2)), Some(stack(&r, "log", 3)))
    );
    let mut e = None;
    click_right(&r, &mut e, &mut cur);
    assert_eq!(
        (e, cur.0),
        (Some(stack(&r, "log", 1)), Some(stack(&r, "log", 2)))
    );
    click_right(&r, &mut a, &mut cur);
    assert_eq!(a, Some(stack(&r, "log", 3)));
    let mut one = Some(stack(&r, "log", 1));
    let mut cur = Cursor::default();
    click_right(&r, &mut one, &mut cur);
    assert_eq!((one, cur.0), (None, Some(stack(&r, "log", 1))));
}

#[test]
fn drag_splits_evenly_or_one_each() {
    let r = reg();
    let mut inv = Inventory::new(5);
    let mut cur = Cursor(Some(stack(&r, "sand", 10)));
    drag(&r, &mut inv, &[0, 1, 2, 2], &mut cur, false);
    assert_eq!([0, 1, 2].map(|i| inv.get(i).unwrap().count), [3, 3, 3]);
    assert_eq!(cur.0, Some(stack(&r, "sand", 1)));
    drag(&r, &mut inv, &[3, 4], &mut cur, true);
    assert_eq!(inv.get(3).unwrap().count, 1);
    assert_eq!(cur.0, None);
    assert_eq!(inv.get(4), None);
}

#[test]
fn quick_move_between_hotbar_and_main() {
    let r = reg();
    let mut p = PlayerInv::new();
    p.inv.set(2, Some(stack(&r, "log", 7)));
    quick_move_within(&r, &mut p.inv, 2, 9..36);
    assert_eq!(p.inv.get(2), None);
    assert_eq!(p.inv.get(9), Some(stack(&r, "log", 7)));
    quick_move_within(&r, &mut p.inv, 9, 0..9);
    assert_eq!(p.inv.get(0), Some(stack(&r, "log", 7)));
}

#[test]
fn double_click_collects_partial_stacks_first() {
    let r = reg();
    let mut inv = Inventory::new(4);
    inv.set(0, Some(stack(&r, "sand", 64)));
    inv.set(1, Some(stack(&r, "sand", 10)));
    inv.set(2, Some(stack(&r, "sand", 20)));
    let mut cur = Cursor(Some(stack(&r, "sand", 30)));
    collect_to_cursor(&r, &mut inv, &mut cur);
    assert_eq!(cur.0, Some(stack(&r, "sand", 64)));
    assert_eq!(inv.get(0), Some(stack(&r, "sand", 60)));
    assert_eq!((inv.get(1), inv.get(2)), (None, None));
}

#[test]
fn sort_merges_orders_and_respects_locks() {
    let r = reg();
    let mut inv = Inventory::new(8);
    inv.set(0, Some(stack(&r, "stone", 1)));
    inv.set(2, Some(stack(&r, "sand", 30)));
    inv.set(3, Some(stack(&r, "sand", 40)));
    inv.set(5, Some(stack(&r, "iron_pick", 1)));
    inv.set(6, Some(stack(&r, "gear", 3)));
    sort::sort_range(&r, &mut inv, 0..8, &[0]);
    assert_eq!(inv.get(0), Some(stack(&r, "stone", 1)));
    assert_eq!(inv.get(1), Some(stack(&r, "iron_pick", 1)));
    assert_eq!(inv.count(r.id("sand").unwrap()), 70);
    assert_eq!(inv.get(2), Some(stack(&r, "sand", 64)));
    assert_eq!(inv.get(3), Some(stack(&r, "sand", 6)));
    assert_eq!(inv.get(4), Some(stack(&r, "gear", 3)));
    assert_eq!(inv.get(5), None);
}

#[test]
fn save_round_trip_and_rejects_bad_data() {
    let r = reg();
    let mut inv = Inventory::new(4);
    inv.set(1, Some(stack(&r, "gear", 12)));
    let text = save::to_json(&r, &inv);
    assert_eq!(save::from_json(&r, &text).unwrap(), inv);
    assert!(save::from_json(&r, &text.replace("gear", "nope")).is_err());
    assert!(save::from_json(&r, &text.replace("12", "999")).is_err());
    assert!(save::from_json(&r, &text.replace("\"version\":1", "\"version\":9")).is_err());
}

#[test]
fn player_scroll_wraps() {
    let mut p = PlayerInv::new();
    p.scroll(-1);
    assert_eq!(p.selected, 8);
    p.scroll(2);
    assert_eq!(p.selected, 1);
}
