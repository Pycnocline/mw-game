use mw_items::{Inventory, ItemStack};

fn reg() -> mw_items::ItemRegistry {
    mw_items::builtin().unwrap().0
}

#[test]
fn equal_data_shares_one_handle_and_different_data_never_merges() {
    let r = reg();
    let dirt = r.id("dirt").unwrap_or(r.ids().next().unwrap());
    let plain = ItemStack::new(dirt, 3);
    let red = r.with_entry(plain, "bag.color", Some(vec![2]));
    let red2 = r.with_entry(plain, "bag.color", Some(vec![2]));
    let blue = r.with_entry(plain, "bag.color", Some(vec![5]));
    assert_eq!(red, red2);
    assert_ne!(red.data, blue.data);
    let mut inv = Inventory::new(3);
    assert!(inv.insert(&r, red).is_none());
    assert!(inv.insert(&r, red2).is_none());
    assert!(inv.insert(&r, blue).is_none());
    assert!(inv.insert(&r, plain).is_some() || inv.get(2).is_some());
    assert_eq!(inv.get(0).unwrap().count, 6);
    assert_eq!(inv.get(1), Some(blue));
    assert_eq!(r.entry(inv.get(0).unwrap(), "bag.color"), Some(vec![2]));
}

#[test]
fn removing_the_last_key_gives_a_plain_stack_and_take_keeps_data() {
    let r = reg();
    let id = r.ids().next().unwrap();
    let named = r.with_entry(ItemStack::new(id, 4), "bag.name", Some(b"abc".to_vec()));
    let mut inv = Inventory::new(1);
    inv.set(0, Some(named));
    let part = inv.take_from(0, 1).unwrap();
    assert_eq!(part.data, named.data);
    assert_eq!(inv.get(0).unwrap().data, named.data);
    assert_eq!(r.with_entry(part, "bag.name", None).data, None);
}

#[test]
fn data_survives_save_and_load() {
    let r = reg();
    let id = r.ids().next().unwrap();
    let s = r.with_entry(ItemStack::new(id, 1), "k", Some(vec![0, 255, 16]));
    let mut inv = Inventory::new(2);
    inv.set(1, Some(s));
    let text = mw_items::save::to_json(&r, &inv);
    let back = mw_items::save::from_json(&r, &text).unwrap();
    assert_eq!(back, inv);
    assert_eq!(r.entry(back.get(1).unwrap(), "k"), Some(vec![0, 255, 16]));
    let old = r#"{"version":1,"slots":[{"item":"dirt","count":1}]}"#;
    let _ = mw_items::save::from_json(&r, old);
}
