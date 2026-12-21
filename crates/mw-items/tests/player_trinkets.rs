//! 饰品槽：取放规则、背包满时不丢、随玩家文件保存、效果换算。
use mw_items::save::{player_from_json, player_to_json};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

fn registry() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
        {"key":"stone","name":"石","category":"material","max_stack":64},
        {"key":"base:trinket_featherfall_charm","name":"缓降护符","category":"material","max_stack":16},
        {"key":"base:trinket_swift_belt_2","name":"疾行腰带","category":"material","max_stack":1}
    ]}"#,
    )
    .unwrap()
}

fn one(reg: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), n)
}

#[test]
fn wearing_takes_one_item_and_applies_its_effect() {
    let reg = registry();
    let mut p = PlayerInv::new();
    p.inv
        .set(0, Some(one(&reg, "base:trinket_featherfall_charm", 2)));
    p.inv
        .set(1, Some(one(&reg, "base:trinket_swift_belt_2", 1)));
    p.inv.set(2, Some(one(&reg, "stone", 1)));
    assert!(p.wear_trinket(&reg, 0));
    assert!(p.wear_trinket(&reg, 1));
    assert!(!p.wear_trinket(&reg, 2), "石头不是饰品");
    assert!(!p.wear_trinket(&reg, 0), "同一种不能戴两件");
    assert_eq!(p.inv.get(0).unwrap().count, 1);
    assert_eq!(p.loadout(&reg).fall_damage(10), 5);
    assert_eq!(p.loadout(&reg).speed(1000), 1150);
}

#[test]
fn a_full_inventory_keeps_the_trinket_on() {
    let reg = registry();
    let mut p = PlayerInv::new();
    p.inv
        .set(0, Some(one(&reg, "base:trinket_swift_belt_2", 1)));
    assert!(p.wear_trinket(&reg, 0));
    for i in 0..p.inv.len() {
        p.inv.set(i, Some(one(&reg, "stone", 64)));
    }
    let slot = (0..p.trinkets.len())
        .find(|&i| p.trinkets.get(i).is_some())
        .unwrap();
    p.unequip_trinket(&reg, slot);
    assert!(p.trinkets.get(slot).is_some());
}

#[test]
fn clicking_respects_slot_kind_and_round_trips_in_the_player_file() {
    let reg = registry();
    let mut p = PlayerInv::new();
    let belt = one(&reg, "base:trinket_swift_belt_2", 1);
    p.cursor.0 = Some(belt);
    p.click_trinket(&reg, 0);
    assert_eq!(p.cursor.0, Some(belt), "头部槽不收腰带");
    p.click_trinket(&reg, 4);
    assert_eq!(p.cursor.0, None);
    let back = player_from_json(&reg, &player_to_json(&reg, &p)).unwrap();
    assert_eq!(back, p);
}
