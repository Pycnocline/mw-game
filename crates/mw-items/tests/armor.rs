//! 护甲属性、纯整数减伤、击退抗性、穿脱交换、磨损与存档兼容性测试。

use mw_items::armor::{ArmorSpec, ArmorStats, ARMOR_SLOTS};
use mw_items::save::{player_from_json, player_to_json};
use mw_items::{ArmorSlot, ItemRegistry, ItemStack, PlayerInv};

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{
          "items": [
            {"key": "stone", "name": "石头", "category": "block", "max_stack": 64},
            {"key": "fiber_helmet", "name": "纤维头盔", "category": "tool", "max_stack": 1,
             "armor": {"slot": "head", "defense": 1, "toughness": 0, "knockback_resistance_permille": 0, "max_durability": 10}},
            {"key": "iron_helmet", "name": "铁头盔", "category": "tool", "max_stack": 1,
             "armor": {"slot": "head", "defense": 2, "toughness": 1, "knockback_resistance_permille": 50, "max_durability": 20}},
            {"key": "iron_chest", "name": "铁胸甲", "category": "tool", "max_stack": 1,
             "armor": {"slot": "chest", "defense": 6, "toughness": 1, "knockback_resistance_permille": 50, "max_durability": 20}},
            {"key": "heavy_chest", "name": "重铁胸甲", "category": "tool", "max_stack": 1,
             "armor": {"slot": "chest", "defense": 20, "toughness": 8, "knockback_resistance_permille": 1000, "max_durability": 50}}
          ]
        }"#,
    )
    .unwrap()
}

#[test]
fn validates_armor_item_definitions() {
    let bad_stack = r#"{"items":[{"key":"h","name":"盔","category":"tool","max_stack":2,
        "armor":{"slot":"head","defense":1,"max_durability":10}}]}"#;
    assert!(ItemRegistry::from_json(bad_stack).is_err());

    let bad_dur = r#"{"items":[{"key":"h","name":"盔","category":"tool","max_stack":1,
        "armor":{"slot":"head","defense":1,"max_durability":0}}]}"#;
    assert!(ItemRegistry::from_json(bad_dur).is_err());

    let bad_kb = r#"{"items":[{"key":"h","name":"盔","category":"tool","max_stack":1,
        "armor":{"slot":"head","defense":1,"knockback_resistance_permille":1001,"max_durability":10}}]}"#;
    assert!(ItemRegistry::from_json(bad_kb).is_err());
}

#[test]
fn reduce_damage_handles_defense_toughness_cap_and_floor() {
    let none = ArmorStats::default();
    assert_eq!(none.reduce_damage(0), 0);
    assert_eq!(none.reduce_damage(7), 7);

    // 20 点护甲、0 韧性：小伤害 4 点，穿透 2000，有效 18000 -> (4*7000+12500)/25000 = 40500/25000 = 1。
    let soft = ArmorStats {
        defense: 20,
        toughness: 0,
        knockback_resistance_permille: 0,
    };
    assert_eq!(soft.reduce_damage(0), 0);
    assert_eq!(soft.reduce_damage(1), 1);
    assert_eq!(soft.reduce_damage(4), 1);
    // 高伤害 40 点，穿透 20000，回落至下限 d_m/5 = 4000 -> (40*21000+12500)/25000 = 34。
    assert_eq!(soft.reduce_damage(40), 34);

    // 同为 20 点护甲、8 韧性：高伤害 40 点，穿透 10000，有效 10000 -> (40*15000+12500)/25000 = 24。
    let tough = ArmorStats {
        defense: 20,
        toughness: 8,
        knockback_resistance_permille: 600,
    };
    assert_eq!(tough.reduce_damage(40), 24);
    assert!(tough.reduce_damage(40) < soft.reduce_damage(40));

    // 超过 20 点护甲仍夹紧到 20_000（最高 80% 减伤）。
    let huge = ArmorStats {
        defense: 50,
        toughness: 100,
        knockback_resistance_permille: 0,
    };
    assert_eq!(huge.reduce_damage(100), 20);
}

#[test]
fn knockback_resistance_scales_and_clamps() {
    let mut stats = ArmorStats::default();
    stats.add(ArmorSpec {
        slot: ArmorSlot::Head,
        defense: 2,
        toughness: 1,
        knockback_resistance_permille: 600,
        max_durability: 10,
    });
    stats.add(ArmorSpec {
        slot: ArmorSlot::Chest,
        defense: 6,
        toughness: 2,
        knockback_resistance_permille: 600,
        max_durability: 10,
    });
    assert_eq!(stats.knockback_resistance_permille, 1_000);
    assert_eq!(
        stats.reduce_knockback_mm_s([6_000, 3_500, -4_000]),
        [0, 0, 0]
    );
    assert_eq!(
        stats.reduce_knockback_f32([6.0, 3.5, -4.0]),
        [0.0, 0.0, 0.0]
    );

    let mid = ArmorStats {
        defense: 15,
        toughness: 4,
        knockback_resistance_permille: 200,
    };
    assert_eq!(
        mid.reduce_knockback_mm_s([6_000, 3_500, -4_000]),
        [4_800, 2_800, -3_200]
    );
    let f = mid.reduce_knockback_f32([5.0, 2.5, -10.0]);
    assert!((f[0] - 4.0).abs() < 1e-5);
    assert!((f[1] - 2.0).abs() < 1e-5);
    assert!((f[2] + 8.0).abs() < 1e-5);
}

#[test]
fn equip_swap_unequip_wear_and_break() {
    let r = reg();
    let fiber_h = ItemStack::new(r.id("fiber_helmet").unwrap(), 1);
    let iron_h = ItemStack::new(r.id("iron_helmet").unwrap(), 1);
    let iron_c = ItemStack::new(r.id("iron_chest").unwrap(), 1);
    let stone = ItemStack::new(r.id("stone").unwrap(), 4);

    let mut p = PlayerInv::new();
    p.inv.set(0, Some(fiber_h));
    p.inv.set(1, Some(iron_h));
    p.inv.set(2, Some(iron_c));
    p.inv.set(3, Some(stone));

    // 非护甲或槽位不符不能穿戴。
    assert!(!p.wear_armor(&r, 3));
    assert!(!p.armor_allows(&r, 1, fiber_h.item));
    assert!(p.armor_allows(&r, 0, fiber_h.item));

    // 快速穿戴并互换头盔。
    assert!(p.wear_armor(&r, 0));
    assert_eq!(p.armor.get(0), Some(fiber_h));
    assert!(p.wear_armor(&r, 1));
    assert_eq!(p.armor.get(0), Some(iron_h));
    assert_eq!(p.inv.get(1), Some(fiber_h));
    assert!(p.wear_armor(&r, 2));

    let stats = p.armor_stats(&r);
    assert_eq!(
        stats,
        ArmorStats {
            defense: 8,
            toughness: 2,
            knockback_resistance_permille: 100,
        }
    );

    // 点击取下胸甲，再放回。
    p.click_armor(&r, 1);
    assert_eq!(p.armor.get(1), None);
    assert_eq!(p.cursor.0, Some(iron_c));
    p.click_armor(&r, 1);
    assert_eq!(p.armor.get(1), Some(iron_c));
    assert_eq!(p.cursor.0, None);

    // 磨损：原始伤害 20 -> 每件扣 5；原始伤害 2 -> 每件扣 1。
    assert_eq!(ArmorStats::durability_wear(0), 0);
    assert_eq!(ArmorStats::durability_wear(2), 1);
    assert_eq!(ArmorStats::durability_wear(20), 5);
    assert_eq!(p.damage_worn_armor(&r, 20), 0);
    assert_eq!(r.armor_durability(p.armor.get(0).unwrap()), Some((15, 20)));
    assert_eq!(p.damage_worn_armor(&r, 60), 2);
    assert_eq!(p.armor.get(0), None);
    assert_eq!(p.armor.get(1), None);

    // 快速卸下。
    p.inv.set(0, None);
    p.armor.set(0, Some(fiber_h));
    p.unequip_armor(&r, 0);
    assert_eq!(p.armor.get(0), None);
    assert_eq!(p.inv.get(0), Some(fiber_h));
}

#[test]
fn json_save_round_trips_armor_and_reads_old_saves_without_armor() {
    let r = reg();
    let mut p = PlayerInv::new();
    let iron_h = ItemStack::new(r.id("iron_helmet").unwrap(), 1);
    let worn = r.damage_armor(iron_h, 7).unwrap();
    p.armor.set(0, Some(worn));
    let json = player_to_json(&r, &p);
    let back = player_from_json(&r, &json).unwrap();
    assert_eq!(back.armor.len(), ARMOR_SLOTS);
    assert_eq!(
        r.armor_durability(back.armor.get(0).unwrap()),
        Some((13, 20))
    );

    // 模拟旧存档去掉 "armor" 字段，应读作 4 个空槽。
    let mut val: serde_json::Value = serde_json::from_str(&json).unwrap();
    val.as_object_mut().unwrap().remove("armor");
    let old = player_from_json(&r, &val.to_string()).unwrap();
    assert_eq!(old.armor.len(), ARMOR_SLOTS);
    assert!(old.armor.slots().iter().all(Option::is_none));
}
