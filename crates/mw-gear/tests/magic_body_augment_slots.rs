//! 身体改装与护符玩法验收：读分片，驱动 `magic_body_augment_slots` 公开接口。
//! 期望值取自登记册说明列：槽数 5 = 1 + 1 + 1 + 2，返还一半，护符位 2 等，手工推导。

use mw_gear::magic_body_augment_slots::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/magic-body-augment-slots/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let found = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    found.unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["magic-body-augment-slots"]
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
    assert_eq!(want.len(), 10);
}

#[test]
fn data_matches_register_text() {
    assert_eq!(entry("base:augment_pod")["fields"]["slots"], 5);
    assert_eq!(entry("base:augment_load_ext")["fields"]["slots"], 2);
    for id in ["night_vision", "high_jump", "heat_resist"] {
        let e = entry(&format!("base:augment_{id}"));
        assert_eq!(e["fields"]["slots"], 1);
        assert_eq!(e["fields"]["refund"], "half_cost");
        assert!(e.get("provisional").is_none());
    }
    assert_eq!(entry("base:charm_slot")["fields"]["count"], 2);
    assert_eq!(entry("base:charm_pouch")["fields"]["capacity"], 128);
    assert_eq!(entry("base:charm_magnet")["fields"]["radius"], 3);
    for id in ["charm_slot", "charm_pouch", "charm_sensor", "charm_magnet"] {
        assert_eq!(entry(&format!("base:{id}"))["provisional"], true);
    }
    let unlocks = entry("base:research_trinket")["fields"]["unlocks"].clone();
    assert_eq!(unlocks.as_array().unwrap().len(), TRINKET_UNLOCKS.len());
}

#[test]
fn pod_has_five_slots_and_load_ext_takes_two() {
    let mut pod = AugmentPod::new();
    pod.install(Augment::LoadExt, 10).unwrap();
    pod.install(Augment::NightVision, 10).unwrap();
    pod.install(Augment::HighJump, 10).unwrap();
    assert_eq!((pod.used(), pod.free()), (4, 1));
    pod.install(Augment::HeatResist, 10).unwrap();
    assert_eq!(pod.free(), 0);
    let err = pod.install(Augment::NightVision, 1).unwrap_err();
    assert_eq!(err, PodError::NoRoom { need: 1, free: 0 });
}

#[test]
fn load_ext_needs_two_free_slots() {
    let mut pod = AugmentPod::new();
    for a in [Augment::NightVision, Augment::HighJump, Augment::HeatResist] {
        pod.install(a, 4).unwrap();
    }
    pod.install(Augment::NightVision, 4).unwrap();
    assert_eq!(pod.free(), 1);
    assert_eq!(
        pod.install(Augment::LoadExt, 4),
        Err(PodError::NoRoom { need: 2, free: 1 })
    );
    assert_eq!(pod.used(), 4, "失败不改状态");
}

#[test]
fn removing_refunds_half_of_paid_cost() {
    let mut pod = AugmentPod::new();
    pod.install(Augment::HighJump, 40).unwrap();
    pod.install(Augment::LoadExt, 7).unwrap();
    assert_eq!(pod.remove(Augment::HighJump), Ok(20));
    assert_eq!(pod.remove(Augment::LoadExt), Ok(3));
    assert_eq!(pod.remove(Augment::LoadExt), Err(PodError::NotInstalled));
    assert_eq!(pod.free(), 5);
    assert_eq!(refund(1), 0);
}

#[test]
fn two_charm_slots_and_no_duplicates() {
    let mut bar = CharmBar::new();
    bar.equip(Charm::Pouch).unwrap();
    assert_eq!(bar.equip(Charm::Pouch), Err(CharmError::Duplicate));
    bar.equip(Charm::Magnet).unwrap();
    assert_eq!(bar.equip(Charm::Sensor), Err(CharmError::Full));
    assert!(bar.unequip(Charm::Pouch));
    bar.equip(Charm::Sensor).unwrap();
    assert!(bar.has(Charm::Sensor) && !bar.has(Charm::Pouch));
}

#[test]
fn pouch_holds_128_of_one_kind() {
    let mut p = Pouch::new();
    assert_eq!(p.deposit("rigid", 100), Some(100));
    assert_eq!(p.deposit("rigid", 100), Some(28));
    assert_eq!(p.amount(), 128);
    assert_eq!(p.deposit("heat", 1), None);
    assert_eq!(p.amount(), 128);
}

#[test]
fn pouch_is_drawn_before_other_stock() {
    let mut p = Pouch::new();
    p.deposit("rigid", 10);
    assert_eq!(p.draw_first("heat", 5), (0, 5));
    assert_eq!(p.draw_first("rigid", 4), (4, 0));
    assert_eq!(p.draw_first("rigid", 20), (6, 14));
    assert_eq!(p.deposit("heat", 3), Some(3), "取空后可换种类");
}

#[test]
fn magnet_reaches_three_blocks_and_can_be_off() {
    assert!(magnet_attracts(true, 3, -3, 0));
    assert!(!magnet_attracts(true, 4, 0, 0));
    assert!(!magnet_attracts(false, 0, 0, 0));
    assert_eq!(SENSOR_ENERGY, 0);
}
