//! 动力服后期组玩法验收：读分片，驱动 `tools_powered_suit_later`。
//! 期望值取自 Issue 说明列（电池 100,000 与每秒 200、电钻 40,000 与每挖 50 与效率 12、
//! 背带 100/100/20、护盾每点 200、药剂最多 3 支、冷却 5 分钟），手工推导。

use mw_gear::break_time_ms;
use mw_gear::tools_powered_suit_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "tools-powered-suit-later";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 14);
}

#[test]
fn battery_t2_holds_100000_and_charges_others_at_most_200_per_second() {
    assert_eq!(BATTERY_T2_CAPACITY, 100_000);
    let e = entry("base:suit_battery_t2");
    assert_eq!(e["fields"]["capacity"], 100_000);
    assert_eq!(e["fields"]["charge_others_per_s_max"], 200);
    let mut bat = PowerCell::full(BATTERY_T2_CAPACITY);
    let mut parts = [PowerCell::empty(40_000), PowerCell::empty(200_000)];
    // 10 秒最多 2000：先充满先到的部件
    let moved = distribute(&mut bat, BATTERY_T2_CHARGE_PER_S, &mut parts, 10);
    assert_eq!(moved, 2_000);
    assert_eq!(bat.charge, 98_000);
    assert_eq!(parts[0].charge, 2_000);
    assert_eq!(parts[1].charge, 0);
    // 第一个部件只差 100 就满：多出的预算流向下一个
    let mut p = [
        PowerCell {
            charge: 39_900,
            capacity: 40_000,
        },
        PowerCell::empty(1_000),
    ];
    assert_eq!(distribute(&mut bat, 200, &mut p, 1), 200);
    assert_eq!((p[0].charge, p[1].charge), (40_000, 100));
    // 电池存量不够时只转存量
    let mut low = PowerCell {
        charge: 150,
        capacity: 100_000,
    };
    let mut t = [PowerCell::empty(1_000)];
    assert_eq!(distribute(&mut low, 200, &mut t, 5), 150);
    assert_eq!(low.charge, 0);
}

#[test]
fn higher_batteries_share_the_slot_and_charge_other_gear() {
    for id in [
        "base:suit_battery_t2",
        "base:suit_battery_t3",
        "base:suit_battery_t4",
    ] {
        assert_eq!(slot_of(id), Some(SuitSlot::Battery));
    }
    for (id, tier) in [("base:suit_battery_t3", 3), ("base:suit_battery_t4", 4)] {
        let e = entry(id);
        assert_eq!(e["tier"], tier);
        assert_eq!(e["fields"]["shares_slot_with"], "base:suit_battery_t2");
        assert_eq!(e["fields"]["charges_handheld_tools"], true);
        assert!(e["fields"]["capacity"].is_null(), "容量未给，不编");
    }
    assert_eq!(slot_of("base:suit_drill_t4"), Some(SuitSlot::Drill));
    assert_eq!(slot_of("base:iron_ingot"), None);
}

#[test]
fn drill_t2_costs_50_per_dig_and_has_efficiency_12() {
    assert_eq!(DRILL_T2_CAPACITY, 40_000);
    let mut d = PowerCell {
        charge: 120,
        capacity: DRILL_T2_CAPACITY,
    };
    assert!(dig(&mut d));
    assert!(dig(&mut d));
    assert_eq!(d.charge, 20);
    assert!(!dig(&mut d), "不足 50 不挖");
    assert_eq!(d.charge, 20);
    // 硬度值 3 的方块：3000 / 12 = 250 毫秒
    assert_eq!(break_time_ms(3, DRILL_T2_EFFICIENCY), 250);
    let e = entry("base:suit_drill_t2");
    assert_eq!(e["fields"]["capacity"], 40_000);
    assert_eq!(e["fields"]["cost_per_dig"], 50);
    assert_eq!(e["fields"]["efficiency"], 12);
}

#[test]
fn precise_mode_takes_one_block_and_is_t4_only() {
    assert!(DrillMode::Area.available(3));
    assert!(!DrillMode::Precise.available(3));
    assert!(DrillMode::Precise.available(4));
    assert_eq!(DrillMode::Area.blocks_taken(9), 9);
    assert_eq!(DrillMode::Precise.blocks_taken(9), 1);
    assert!(DrillMode::Precise.drops_block_as_is());
    assert!(!DrillMode::Area.drops_block_as_is());
    let e = entry("base:ui_drill_precise");
    assert_eq!(e["kind"], "data");
    assert_eq!(e["fields"]["blocks_taken"], 1);
    assert_eq!(e["fields"]["affects_chain_mining"], false);
    assert_eq!(entry("base:suit_drill_t4")["fields"]["precise_mode"], true);
    assert_eq!(entry("base:suit_drill_t3")["fields"]["precise_mode"], false);
}

#[test]
fn thruster_drains_100_100_20_per_second_and_falls_back_when_empty() {
    let mut c = PowerCell::full(THRUSTER_CAPACITY);
    let r = thrust(&mut c, ThrusterMode::Ascend, 3);
    assert_eq!((r.powered_secs, r.used, r.depleted), (3, 300, false));
    assert_eq!(thrust(&mut c, ThrusterMode::Hover, 2).used, 200);
    assert_eq!(thrust(&mut c, ThrusterMode::Glide, 10).used, 200);
    assert_eq!(c.charge, 200_000 - 300 - 200 - 200);
    // 只剩 250 电：上升 5 秒只够 2 秒，不够整秒的 50 不扣，之后进入缓降
    let mut low = PowerCell {
        charge: 250,
        capacity: THRUSTER_CAPACITY,
    };
    let r = thrust(&mut low, ThrusterMode::Ascend, 5);
    assert_eq!((r.powered_secs, r.used, r.depleted), (2, 200, true));
    assert_eq!(low.charge, 50);
    let e = entry("base:suit_thruster_t3");
    assert_eq!(e["fields"]["capacity"], 200_000);
    assert_eq!(e["fields"]["glide_per_s"], 20);
}

#[test]
fn hover_lock_costs_half_of_ascent() {
    assert_eq!(ThrusterMode::HoverLock.cost_per_s(), 50);
    let mut c = PowerCell::full(THRUSTER_CAPACITY);
    assert_eq!(thrust(&mut c, ThrusterMode::HoverLock, 4).used, 200);
    let e = entry("base:ui_suit_hover");
    assert_eq!(e["fields"]["cost_percent_of_ascend"], 50);
    assert_eq!(e["fields"]["depleted_slow_fall_unchanged"], true);
    assert!(
        e["fields"]["altitude_limit"].is_null(),
        "高度限制未给，不编"
    );
}

#[test]
fn shield_costs_200_per_point_and_warns_without_relay() {
    assert_eq!(SHIELD_CAPACITY, 500_000);
    let mut c = PowerCell::full(SHIELD_CAPACITY);
    let a = shield_absorb(&mut c, true, 10).unwrap();
    assert_eq!((a.blocked, a.passed), (10, 0));
    assert_eq!(c.charge, 500_000 - 2_000);
    // 只剩 500 电：挡 2 点，其余 3 点落到身上
    let mut low = PowerCell {
        charge: 500,
        capacity: SHIELD_CAPACITY,
    };
    let a = shield_absorb(&mut low, true, 5).unwrap();
    assert_eq!((a.blocked, a.passed), (2, 3));
    assert_eq!(low.charge, 100);
    // 没连中继：明确报错，不扣电
    let mut c2 = PowerCell::full(SHIELD_CAPACITY);
    assert_eq!(
        shield_absorb(&mut c2, false, 10),
        Err(SuitError::NoShieldRelay)
    );
    assert_eq!(c2.charge, SHIELD_CAPACITY);
    let e = entry("base:suit_shield_chest_t4");
    assert_eq!(e["tier"], 4);
    assert_eq!(e["fields"]["cost_per_damage"], 200);
}

#[test]
fn medkit_needs_a_vial_and_power_and_cools_down_five_minutes() {
    assert_eq!(MEDKIT_COOLDOWN_MS, 300_000);
    let mut kit = Medkit::default();
    let mut cell = PowerCell::full(10_000);
    let mut vials = 2;
    assert_eq!(kit.use_once(1_000, &mut cell, &mut vials, 500), Ok(()));
    assert_eq!((vials, cell.charge), (1, 9_500));
    // 冷却到 301_000 毫秒
    assert_eq!(
        kit.use_once(100_000, &mut cell, &mut vials, 500),
        Err(MedkitError::Cooldown(201_000))
    );
    assert_eq!((vials, cell.charge), (1, 9_500), "冷却中不扣任何东西");
    assert_eq!(kit.use_once(301_000, &mut cell, &mut vials, 500), Ok(()));
    assert_eq!(vials, 0);
    assert_eq!(
        kit.use_once(700_000, &mut cell, &mut vials, 500),
        Err(MedkitError::NoVial)
    );
    let mut dry = PowerCell::empty(10_000);
    let mut v = 1;
    let mut fresh = Medkit::default();
    assert_eq!(
        fresh.use_once(0, &mut dry, &mut v, 500),
        Err(MedkitError::NoPower)
    );
    assert_eq!(v, 1);
    let e = entry("base:suit_medkit_t4");
    assert_eq!(e["fields"]["cooldown_s"], 300);
    assert_eq!(e["fields"]["uses_vials"], 1);
    assert_eq!(e["fields"]["vial_source"], "production_line");
    assert!(e["fields"]["power_cost"].is_null(), "耗电未给，不编");
}

#[test]
fn nano_vials_cap_at_three_in_the_pack() {
    assert_eq!(VIAL_CAP, 3);
    assert_eq!(add_vials(0, 2), (2, 0));
    assert_eq!(add_vials(2, 4), (3, 3));
    assert_eq!(add_vials(3, 1), (3, 1));
    let e = entry("base:nano_vial");
    assert_eq!(e["fields"]["carry_max"], 3);
    assert_eq!(e["fields"]["from_mob_drop"], false);
    assert_eq!(e["tier"], 4);
}

#[test]
fn status_panel_lists_parts_and_warns_about_missing_relay() {
    let parts = vec![
        PartStatus {
            name: "背包电池".into(),
            enabled: true,
            cell: PowerCell {
                charge: 90_000,
                capacity: 100_000,
            },
            is_shield: false,
        },
        PartStatus {
            name: "护盾胸甲".into(),
            enabled: false,
            cell: PowerCell {
                charge: 0,
                capacity: 500_000,
            },
            is_shield: true,
        },
    ];
    let lines = status_lines(&parts, false);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "背包电池：开，电量 90000/100000");
    assert_eq!(lines[1], "护盾胸甲：关，电量 0/500000");
    assert!(lines[2].contains("未连接"), "没有中继必须明确提示");
    let ok = status_lines(&parts, true);
    assert!(ok[2].contains("已连接"));
    // 没有护盾部件时不出现中继行
    assert_eq!(status_lines(&parts[..1], false).len(), 1);
    assert_eq!(
        entry("base:ui_suit_status")["fields"]["warn_when_shield_without_relay"],
        true
    );
}

#[test]
fn charge_dock_is_a_t2_block_with_unset_power_tier() {
    let e = entry("base:charge_dock");
    assert_eq!(e["kind"], "block");
    assert_eq!(e["tier"], 2);
    assert_eq!(e["fields"]["checks_input_face_power_tier"], true);
    assert!(
        e["fields"]["required_power_tier"].is_null(),
        "等级未给，不编"
    );
}
