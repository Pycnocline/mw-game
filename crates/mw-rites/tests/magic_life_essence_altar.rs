//! 生质祭坛组玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_rites::magic_life_essence_altar::*;
use mw_rites::{Account, Altar, AltarTier, RiteError};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-life-essence-altar";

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
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    };
    let want = ids(&plan[GROUP]);
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 20);
}

#[test]
fn cores_match_register_text() {
    let want = [(0u64, 0u8), (8, 2), (12, 3)];
    for (c, (slots, _)) in CORES.iter().zip(want) {
        let e = entry(c.id);
        assert_eq!(e["fields"]["rune_slots"], slots);
        assert_eq!(e["fields"]["base_cap_ml"], 10_000);
        assert_eq!(e["fields"]["base_speed_per_s"], 20);
        assert_eq!(u64::from(c.slots), slots);
    }
    assert!(!entry("base:life_altar_core_t2")["provisional"]
        .as_bool()
        .unwrap());
    assert!(entry("base:life_altar_core_t3")["provisional"]
        .as_bool()
        .unwrap());
}

#[test]
fn t1_altar_has_base_cap_and_speed_and_no_runes() {
    let a = Altar::new(AltarTier::T1, 0, 0).unwrap();
    assert_eq!((a.cap_ml(), a.speed_per_s()), (10_000, 20));
    assert!(Altar::new(AltarTier::T1, 1, 0).is_err());
    // 10_000 毫升按每秒 20 毫升灌注 = 500 秒。
    assert_eq!(a.run_ms(10_000, 10_000, 20), 500_000);
}

#[test]
fn t2_runes_expand_and_speed_up() {
    // 8 个符文位：3 容量 + 5 速度 = 10_000+3*2_000, 20+5*5。
    let a = Altar::new(AltarTier::T2, 3, 5).unwrap();
    assert_eq!((a.cap_ml(), a.speed_per_s()), (16_000, 45));
    assert!(Altar::new(AltarTier::T2, 4, 5).is_err());
    let l = Loadout {
        capacity: 3,
        speed: 5,
        ..Loadout::default()
    };
    assert_eq!(check_loadout(AltarTier::T2, &l), Ok(()));
    let over = Loadout {
        capacity: 4,
        speed: 5,
        ..Loadout::default()
    };
    assert!(matches!(
        check_loadout(AltarTier::T2, &over),
        Err(RiteError::Full(_))
    ));
}

#[test]
fn t3_has_twelve_slots_and_special_runes() {
    let l = Loadout {
        capacity: 4,
        speed: 4,
        efficiency: 2,
        flow: 2,
    };
    assert_eq!(check_loadout(AltarTier::T3, &l), Ok(()));
    let over = Loadout {
        flow: 13,
        ..Loadout::default()
    };
    assert!(check_loadout(AltarTier::T3, &over).is_err());
    let eff = Loadout {
        efficiency: 1,
        ..Loadout::default()
    };
    assert!(matches!(
        check_loadout(AltarTier::T2, &eff),
        Err(RiteError::TierTooLow(_))
    ));
    assert!(Altar::new(AltarTier::T3, 6, 6).is_ok());
    assert!(Altar::new(AltarTier::T3, 7, 6).is_err());
}

#[test]
fn efficiency_rune_reduces_cost_with_ceil_and_cap() {
    // 1000 毫升：1 枚 -5% = 950；4 枚 -20% = 800；5 枚仍按 4 枚。
    assert_eq!(infusion_cost_ml(1000, 0), 1000);
    assert_eq!(infusion_cost_ml(1000, 1), 950);
    assert_eq!(infusion_cost_ml(1000, 4), 800);
    assert_eq!(infusion_cost_ml(1000, 5), 800);
    // 33 毫升 × 95% = 31.35，向上取整 32。
    assert_eq!(infusion_cost_ml(33, 1), 32);
    assert_eq!(infusion_cost_ml(0, 4), 0);
    assert_eq!(
        entry("base:life_altar_rune_efficiency")["fields"]["max_effective"],
        4
    );
}

#[test]
fn flow_rune_scales_transfer_with_cap() {
    assert_eq!(orb_flow_per_s(40, 0), 40);
    assert_eq!(orb_flow_per_s(40, 2), 60);
    assert_eq!(orb_flow_per_s(40, 4), 80);
    assert_eq!(orb_flow_per_s(40, 9), 80);
    assert!(entry("base:life_altar_rune_flow")["provisional"]
        .as_bool()
        .unwrap());
}

#[test]
fn orbs_reactor_and_account() {
    for (id, level, cap) in ORBS {
        let e = entry(id);
        assert_eq!(e["fields"]["account_cap_ml"], cap);
        assert_eq!(e["provisional"].as_bool().unwrap(), level == 3);
        assert_eq!(mw_rites::account_cap(level), cap);
    }
    // 反应釜每份 20 毫升：250 份 = 5_000 毫升，恰好灌满一级宝珠账户。
    assert_eq!(convert_waste_ml(250), 5_000);
    let mut acc = Account::new(1, 0).unwrap();
    acc.deposit(convert_waste_ml(250)).unwrap();
    assert_eq!(acc.balance_ml(), 5_000);
    assert_eq!(acc.deposit(convert_waste_ml(1)), Err(RiteError::NoCapacity));
    assert_eq!(entry("base:life_reactor")["fields"]["ml_per_unit"], 20);
}

#[test]
fn area_research_unlocks_listed_devices() {
    let e = entry("base:research_area_device");
    let got: Vec<&str> = e["fields"]["unlocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(got, AREA_UNLOCKS);
    assert!(entry("base:area_lighter")["provisional"].as_bool().unwrap());
    assert!(entry("base:area_irrigator")["provisional"]
        .as_bool()
        .unwrap());
}
