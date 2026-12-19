//! 完整装配下的背包扩容与收纳部件。

use mw_content::default_items;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

fn stack(r: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(r.id(key).unwrap(), n)
}

fn fresh() -> (ItemRegistry, PlayerInv) {
    let (reg, _) = default_items().unwrap();
    let mut p = PlayerInv::new();
    assert!(p.sync(&reg).is_empty());
    (reg, p)
}

#[test]
fn straps_add_slots_and_cores_multiply_stacks() {
    let (reg, mut p) = fresh();
    assert_eq!(
        (p.inv.len(), reg.max_stack(reg.id("stone").unwrap())),
        (36, 64)
    );
    p.upgrades.set(0, Some(stack(&reg, "strap", 1)));
    p.upgrades.set(1, Some(stack(&reg, "strap", 1)));
    p.upgrades.set(3, Some(stack(&reg, "bulk_core", 1)));
    assert!(p.sync(&reg).is_empty());
    assert_eq!(p.inv.len(), 54);
    assert_eq!(reg.max_stack(reg.id("stone").unwrap()), 128);
    assert_eq!(reg.max_stack(reg.id("iron_pick").unwrap()), 1, "工具不叠放");
    p.upgrades.set(4, Some(stack(&reg, "bulk_core", 1)));
    p.sync(&reg);
    assert_eq!(reg.max_stack(reg.id("stone").unwrap()), 256);
}

#[test]
fn removing_a_strap_moves_items_into_free_slots_or_hands_them_back() {
    let (reg, mut p) = fresh();
    p.upgrades.set(0, Some(stack(&reg, "strap", 1)));
    p.sync(&reg);
    p.inv.set(40, Some(stack(&reg, "coal", 5)));
    p.upgrades.set(0, None);
    assert!(p.sync(&reg).is_empty());
    assert_eq!((p.inv.len(), p.inv.count(reg.id("coal").unwrap())), (36, 5));
    p.upgrades.set(0, Some(stack(&reg, "strap", 1)));
    p.sync(&reg);
    for i in 0..45 {
        p.inv.set(i, Some(stack(&reg, "iron_pick", 1)));
    }
    p.upgrades.set(0, None);
    let left = p.sync(&reg);
    assert_eq!(left.len(), 9, "满了就交给调用方丢出");
}

#[test]
fn pack_keeps_contents_on_upgrade_and_rejects_nesting() {
    let (reg, mut p) = fresh();
    let pouch = reg.id("pouch").unwrap();
    assert!(p.back_allows(&reg, pouch));
    assert!(!p.back_allows(&reg, reg.id("stone").unwrap()));
    p.back.set(0, Some(stack(&reg, "pouch", 1)));
    p.sync(&reg);
    assert_eq!(p.pack.len(), 9);
    assert!(!p.pack_allows(&reg, pouch), "包里不能放包");
    assert!(!p.pack_allows(&reg, reg.id("strap").unwrap()));
    p.pack.set(2, Some(stack(&reg, "coal", 9)));
    p.back.set(0, Some(stack(&reg, "leather_pack", 1)));
    assert!(p.sync(&reg).is_empty());
    assert_eq!(p.pack.len(), 18);
    assert_eq!(p.pack.get(2), Some(stack(&reg, "coal", 9)), "升级保留内容");
}

#[test]
fn pickups_overflow_into_the_pack_and_taking_it_off_spills_back() {
    let (reg, mut p) = fresh();
    p.back.set(0, Some(stack(&reg, "pouch", 1)));
    p.sync(&reg);
    let stone = reg.id("stone").unwrap();
    for i in 0..36 {
        p.inv.set(i, Some(ItemStack::new(stone, 64)));
    }
    assert_eq!(p.give(&reg, ItemStack::new(stone, 64)), None);
    assert_eq!(p.pack.count(stone), 64);
    p.pack.set(1, None);
    p.back.set(0, None);
    assert_eq!(p.sync(&reg).len(), 1, "背包满了，摘下包时溢出的丢出");
    assert_eq!(p.pack.len(), 0);
}

#[test]
fn slots_only_accept_the_matching_part() {
    let (reg, p) = fresh();
    let (strap, core) = (reg.id("strap").unwrap(), reg.id("bulk_core").unwrap());
    assert!(p.upgrade_allows(&reg, 0, strap) && !p.upgrade_allows(&reg, 3, strap));
    assert!(p.upgrade_allows(&reg, 3, core) && !p.upgrade_allows(&reg, 0, core));
}

#[test]
fn player_save_round_trips_with_expanded_stacks() {
    let (reg, mut p) = fresh();
    p.upgrades.set(0, Some(stack(&reg, "strap", 1)));
    p.upgrades.set(3, Some(stack(&reg, "bulk_core", 1)));
    p.back.set(0, Some(stack(&reg, "pouch", 1)));
    p.sync(&reg);
    p.inv.set(40, Some(stack(&reg, "stone", 120)));
    p.pack.set(1, Some(stack(&reg, "coal", 7)));
    p.select(3);
    p.toggle_lock(40);
    let text = mw_items::save::player_to_json(&reg, &p);
    let (reg2, _) = default_items().unwrap();
    let q = mw_items::save::player_from_json(&reg2, &text).unwrap();
    assert_eq!((q.inv.len(), q.pack.len(), q.selected), (45, 9, 3));
    assert_eq!(q.inv.get(40), Some(stack(&reg2, "stone", 120)));
    assert_eq!(q.locked, vec![40]);
    assert_eq!(q.pack.get(1), Some(stack(&reg2, "coal", 7)));
    let bad = text.replace("\"count\":120", "\"count\":999");
    assert!(mw_items::save::player_from_json(&reg2, &bad).is_err());
}

#[test]
fn items_already_in_the_pack_are_picked_up_into_it_first() {
    let (reg, mut p) = fresh();
    p.back.set(0, Some(stack(&reg, "pouch", 1)));
    p.sync(&reg);
    p.pack.set(0, Some(stack(&reg, "coal", 10)));
    assert_eq!(p.give(&reg, stack(&reg, "coal", 20)), None);
    assert_eq!(p.pack.count(reg.id("coal").unwrap()), 30, "煤进了包");
    assert_eq!(p.inv.count(reg.id("coal").unwrap()), 0);
    assert_eq!(p.give(&reg, stack(&reg, "stone", 5)), None);
    assert_eq!(
        p.inv.count(reg.id("stone").unwrap()),
        5,
        "包里没有的照旧进主背包"
    );
    assert_eq!(p.pack.count(reg.id("stone").unwrap()), 0);
}

#[test]
fn a_full_pack_lets_the_rest_fall_back_to_the_main_inventory() {
    let (reg, mut p) = fresh();
    p.back.set(0, Some(stack(&reg, "pouch", 1)));
    p.sync(&reg);
    let coal = reg.id("coal").unwrap();
    for i in 0..p.pack.len() {
        p.pack
            .set(i, Some(stack(&reg, "coal", reg.max_stack(coal))));
    }
    assert_eq!(p.give(&reg, stack(&reg, "coal", 5)), None);
    assert_eq!(p.inv.count(coal), 5, "包满了，多出的进主背包，不丢");
}

#[test]
fn swap_hands_trades_the_held_slot_with_the_offhand_and_saves() {
    let (reg, mut p) = fresh();
    p.inv.set(0, Some(stack(&reg, "stone", 5)));
    p.off.set(0, Some(stack(&reg, "torch", 3)));
    p.swap_hands();
    assert_eq!(p.held(), Some(stack(&reg, "torch", 3)));
    assert_eq!(p.off_held(), Some(stack(&reg, "stone", 5)));
    let text = mw_items::save::player_to_json(&reg, &p);
    let q = mw_items::save::player_from_json(&reg, &text).unwrap();
    assert_eq!(q.off_held(), Some(stack(&reg, "stone", 5)));
}
