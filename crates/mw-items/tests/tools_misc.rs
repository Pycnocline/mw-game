//! 工具与装备零散条目的玩法验收：读分片，驱动 `tools_misc`。
//! 期望值取自 Issue 说明列（5/10/15%、24 格、45 度、100/150/200/250、亮度 3/8/10/5/12、
//! 半径 8 与 16、9 种物品等）并手工推导，不取自被测实现。

use mw_items::tools_misc::combat::*;
use mw_items::tools_misc::light::*;
use mw_items::tools_misc::stash::*;
use mw_items::tools_misc::ui::*;
use mw_items::{Inventory, ItemRegistry, ItemStack};
use serde_json::Value;
use std::collections::BTreeSet;

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read("shards/tools-misc/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let want: BTreeSet<String> = read("shard-plan.json")["tools-misc"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = read("shards/tools-misc/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 24);
    assert_eq!(want, have);
}

#[test]
fn crafter_ring_refunds_and_keeps_remainder() {
    // 1 型 5%：每次 8 件得 40，累计 120 才返还 1 件，余 20。
    let mut r = CrafterRing::new(1).unwrap();
    assert_eq!((r.refund(8), r.carry()), (0, 40));
    assert_eq!((r.refund(8), r.carry()), (0, 80));
    assert_eq!((r.refund(8), r.carry()), (1, 20));
    // 3 型 15%：20 件得 300，返还 3 件，无余量。
    let mut r3 = CrafterRing::new(3).unwrap();
    assert_eq!((r3.refund(20), r3.carry()), (3, 0));
    // 2 型 10%：15 件得 150，返还 1 件余 50；再来 5 件 50+50=100，返还 1 件。
    let mut r2 = CrafterRing::new(2).unwrap();
    assert_eq!((r2.refund(15), r2.carry()), (1, 50));
    assert_eq!((r2.refund(5), r2.carry()), (1, 0));
    assert!(CrafterRing::new(0).is_none() && CrafterRing::new(4).is_none());
    for (n, p) in [(1, 5), (2, 10), (3, 15)] {
        assert_eq!(
            entry(&format!("base:trinket_crafter_ring_{n}"))["fields"]["refund_pct"],
            p
        );
    }
}

#[test]
fn sensor_sees_only_hostile_within_24() {
    let o = (0, 0, 0);
    assert!(!sensor_signal(o, &[]));
    assert!(sensor_signal(o, &[((24, 0, 0), Faction::Hostile)]));
    assert!(!sensor_signal(o, &[((25, 0, 0), Faction::Hostile)]));
    // 玩家与中立不触发。
    assert!(!sensor_signal(
        o,
        &[((1, 0, 0), Faction::Player), ((2, 0, 0), Faction::Neutral)]
    ));
    // 敌人离开后信号撤销。
    let near = [((10, 0, 0), Faction::Hostile)];
    let gone = [((40, 0, 0), Faction::Hostile)];
    assert!(sensor_signal(o, &near) && !sensor_signal(o, &gone));
    assert_eq!(entry("base:mob_sensor")["fields"]["radius"], 24);
}

#[test]
fn shield_blocks_front_arc_with_full_values() {
    let wood = entry("base:shield_wood");
    assert_eq!(wood["fields"]["full_value"], 100);
    assert_eq!(wood["provisional"], Value::Null);
    for (kind, v, id) in [
        (ShieldKind::Wood, 100, "wood"),
        (ShieldKind::Bronze, 150, "bronze"),
        (ShieldKind::Steel, 200, "steel"),
        (ShieldKind::Titanium, 250, "titanium"),
    ] {
        assert_eq!(Shield::new(kind).value, v);
        let e = entry(&format!("base:shield_{id}"));
        assert_eq!(e["fields"]["full_value"], v);
        assert_eq!(e["provisional"] == true, id != "wood");
    }
    let facing = (0, 1);
    // 正前方、正好 45 度挡；46 度附近（(10,9) 约 48 度）、侧面、背后不挡。
    assert!(within_guard_arc(facing, (0, 5)));
    assert!(within_guard_arc(facing, (3, 3)));
    assert!(within_guard_arc(facing, (-3, 3)));
    assert!(!within_guard_arc(facing, (10, 9)));
    assert!(!within_guard_arc(facing, (1, 0)));
    assert!(!within_guard_arc(facing, (0, -1)));
    let mut s = Shield::new(ShieldKind::Wood);
    assert_eq!(s.guard(true, facing, (0, 1), 30), 0);
    assert_eq!(s.value, 70);
    assert_eq!(s.guard(false, facing, (0, 1), 30), 30);
    assert_eq!(s.guard(true, facing, (1, 0), 30), 30);
    assert_eq!(s.value, 70);
    // 超过剩余格挡值的部分穿透。
    assert_eq!(s.guard(true, facing, (0, 1), 100), 30);
    assert_eq!(s.value, 0);
}

#[test]
fn calm_charm_shrinks_guard_radius_only_for_calm_guardians() {
    assert_eq!((guard_radius(false), guard_radius(true)), (16, 8));
    // 距离 12 格：无护符转敌对，有护符不转。
    assert!(guardian_hostile(false, false, 12 * 12));
    assert!(!guardian_hostile(false, true, 12 * 12));
    assert!(guardian_hostile(false, true, 8 * 8));
    assert!(!guardian_hostile(false, false, 17 * 17));
    // 已转敌对的不受影响。
    assert!(guardian_hostile(true, true, 100 * 100));
}

#[test]
fn light_rules_follow_brightness_numbers() {
    assert_eq!(
        (GLOW_BRIGHTNESS, LAMP_BRIGHTNESS, CAMPFIRE_BRIGHTNESS),
        (10, 5, 12)
    );
    assert_eq!(entry("base:glow_block")["fields"]["brightness"], 10);
    assert_eq!(entry("base:indicator_lamp")["fields"]["brightness"], 5);
    assert_eq!(entry("base:campfire")["fields"]["brightness"], 12);
    assert_eq!(lamp_color(Status::Normal), LampColor::Green);
    assert_eq!(lamp_color(Status::Warning), LampColor::Yellow);
    assert_eq!(lamp_color(Status::Fault), LampColor::Red);
    let at = (0, 0, 0);
    assert!(wanderer_spawns(3, true, true, &[], at));
    assert!(!wanderer_spawns(4, true, true, &[], at));
    assert!(!wanderer_spawns(0, false, true, &[], at));
    assert!(!wanderer_spawns(0, true, false, &[], at));
    // 营火 8 格内不生成，9 格外照常。
    assert!(!wanderer_spawns(0, true, true, &[(8, 0, 0)], at));
    assert!(wanderer_spawns(0, true, true, &[(9, 0, 0)], at));
    assert_eq!(CAMPFIRE_BURN_MS, 480_000);
    // 亮度提示。
    let r = light_readout(2, true, &[], at);
    assert_eq!((r.brightness, r.hostile_spawn), (2, true));
    assert!(!light_readout(9, true, &[], at).hostile_spawn);
}

#[test]
fn night_lens_headlamp_and_darkness_option() {
    assert_eq!(screen_brightness(2, true), 8);
    assert_eq!(screen_brightness(12, true), 12);
    assert_eq!(screen_brightness(2, false), 2);
    // 镜片只改画面，不改生成：亮度 2 仍会生成游荡者。
    assert!(wanderer_spawns(2, true, true, &[], (0, 0, 0)));
    assert!(lens_fits(ArmorSlot::Helmet));
    for s in [ArmorSlot::Chest, ArmorSlot::Legs, ArmorSlot::Boots] {
        assert!(!lens_fits(s));
    }
    assert!(!head_choice_valid(true, true));
    assert!(head_choice_valid(true, false) && head_choice_valid(false, true));
    assert_eq!(entry("base:trinket_headlamp")["fields"]["light"], 8);
    // 夜晚亮度选项只能调低。
    assert!(can_change_darkness(Darkness::Standard, Darkness::Dark));
    assert!(can_change_darkness(Darkness::Dim, Darkness::Dim));
    assert!(!can_change_darkness(Darkness::Dark, Darkness::Standard));
    assert_eq!(night_floor(Darkness::Standard, false), Some(4));
    assert_eq!(night_floor(Darkness::Standard, true), Some(2));
    assert_eq!(night_floor(Darkness::Dark, false), None);
}

#[test]
fn ui_rules_show_what_the_design_lists() {
    let sneak = look_info("炉", Some(2), Some("运行"), true, Some(40), Some("供电"));
    assert_eq!(
        (sneak.batch_progress, sneak.power.as_deref()),
        (Some(40), Some("供电"))
    );
    let stand = look_info("炉", Some(2), Some("运行"), false, Some(40), Some("供电"));
    assert_eq!(
        (stand.batch_progress, stand.power, stand.mining_need),
        (None, None, Some(2))
    );
    // 容器浮窗：合并同种，只取前 9 种。
    let reg = ItemRegistry::from_json(
        r#"{"items": [{"key": "a", "name": "甲", "category": "block", "max_stack": 64}]}"#,
    )
    .unwrap();
    let a = reg.id("a").unwrap();
    let stacks: Vec<ItemStack> = (0..12)
        .map(|i| ItemStack::new(mw_items::ItemId(i), 1))
        .chain([ItemStack::new(a, 5)])
        .collect();
    let view = container_preview(&stacks);
    assert_eq!(view.len(), 9);
    assert_eq!(view[a.0 as usize], (a, 6));
    // 耐久条与护甲值。
    let bar = durability_bar(40, 100, 2, 1);
    assert_eq!(
        (bar.remaining, bar.grey, bar.mod_slots_left),
        (60, false, 1)
    );
    assert!(durability_bar(100, 100, 2, 2).grey);
    assert_eq!(armor_total(&[3, 5, 4, 2]), 14);
    // 生物信息只列已发现掉落。
    let drops = vec!["骨".to_owned(), "皮".to_owned(), "核".to_owned()];
    let known: BTreeSet<String> = ["核".to_owned(), "骨".to_owned()].into();
    assert_eq!(visible_drops(&drops, &known), vec!["骨", "核"]);
}

#[test]
fn bookmarks_and_rates() {
    let mut b = Bookmarks::default();
    assert!(b.toggle("r2") && b.toggle("r1"));
    assert_eq!(b.list(), vec!["r1", "r2"]);
    assert!(!b.toggle("r1"));
    assert!(!b.has("r1") && b.has("r2"));
    // 2 件 / 3 秒 = 40 件每分钟；7 件 / 20 秒 = 21 件每分钟。
    assert_eq!(rate_per_minute(2, 3000), Some(40));
    assert_eq!(rate_per_minute(7, 20_000), Some(21));
    assert_eq!(rate_per_minute(1, 0), None);
}

#[test]
fn relic_chest_keeps_items_for_owner_and_team() {
    let reg = ItemRegistry::from_json(
        r#"{"items": [{"key": "a", "name": "甲", "category": "block", "max_stack": 64}]}"#,
    )
    .unwrap();
    let a = reg.id("a").unwrap();
    let mut inv = Inventory::new(4);
    inv.insert(&reg, ItemStack::new(a, 10));
    let mut chest = RelicChest::collect((3, 64, -2), 7, &[8, 9], &mut inv);
    assert_eq!(inv.count(a), 0);
    assert_eq!(chest.pos, (3, 64, -2));
    assert!(chest.can_open(7) && chest.can_open(9));
    assert!(!chest.can_open(1));
    assert!(chest.open(1).is_none() && chest.take_all(1).is_none());
    assert_eq!(chest.open(8).unwrap(), [ItemStack::new(a, 10)]);
    assert_eq!(chest.take_all(7).unwrap(), vec![ItemStack::new(a, 10)]);
    assert!(chest.open(7).unwrap().is_empty());
    assert!(chest.survives_explosion());
}

#[test]
fn decor_bag_has_no_functional_content_or_pity() {
    assert_eq!(
        DECOR_CONTENT,
        ["carpet", "display_frame", "tile_skin", "dye"]
    );
    let counts = DECOR_BAG_COUNTS_FOR_PITY;
    assert!(!std::hint::black_box(counts));
    let e = entry("base:reward_bag_decor");
    assert_eq!(e["fields"]["functional_gear"], false);
    assert_eq!(e["fields"]["counts_for_pity"], false);
}
