//! 合成格随玩家文件保存：非空才写出，旧档没有这一项照常读。
use mw_items::save::{player_from_json, player_to_json};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};

fn registry() -> ItemRegistry {
    ItemRegistry::from_json(r#"{"items":[{"key":"stone","name":"石","category":"material"}]}"#)
        .unwrap()
}

#[test]
fn a_non_empty_grid_round_trips_and_an_empty_one_is_not_written() {
    let reg = registry();
    let id = reg.id("stone").unwrap();
    let mut p = PlayerInv::new();
    let plain = player_to_json(&reg, &p);
    assert!(!plain.contains("\"grid\""), "空格不写字段，存档与以前一致");
    assert_eq!(player_from_json(&reg, &plain).unwrap(), p);
    p.grid.set(4, Some(ItemStack::new(id, 3)));
    let raw = player_to_json(&reg, &p);
    assert!(raw.contains("\"grid\""));
    let back = player_from_json(&reg, &raw).unwrap();
    assert_eq!(back.grid.get(4), Some(ItemStack::new(id, 3)));
    assert_eq!(back, p);
}
