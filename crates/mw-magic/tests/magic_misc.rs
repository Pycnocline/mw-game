//! 零散条目组玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_magic::magic_misc::*;
use mw_magic::{dissolve_ms, Burner, Essence, Furnace, Spectrum};
use mw_power::{Port, PowerClient};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-misc";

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
    assert_eq!(want.len(), 31);
}

#[test]
fn merge_table_costs_twenty_tough_and_steam_once() {
    let c = &entry("base:merge_table")["fields"]["cost"];
    assert_eq!(
        (c["tough"].as_u64(), c["steam"].as_u64()),
        (Some(20), Some(20))
    );
    let mut s = Spectrum::new(&[(Essence::Tough, 25), (Essence::Steam, 20)]);
    assert_eq!(
        merge_gear("chest", false, "chest", false, &mut s).as_deref(),
        Ok("chest")
    );
    assert_eq!((s[Essence::Tough], s[Essence::Steam]), (5, 0));
    // 已合并、部位不同、材料不足都拒绝且不扣。
    let mut s = Spectrum::new(&[(Essence::Tough, 19), (Essence::Steam, 40)]);
    assert_eq!(
        merge_gear("chest", false, "chest", false, &mut s),
        Err(MiscError::Short(1))
    );
    assert_eq!(
        merge_gear("chest", true, "chest", false, &mut s),
        Err(MiscError::AlreadyMerged)
    );
    assert_eq!(
        merge_gear("chest", false, "legs", false, &mut s),
        Err(MiscError::SlotMismatch)
    );
    assert_eq!((s[Essence::Tough], s[Essence::Steam]), (19, 40));
    assert_eq!(
        entry("base:merged_gear_mark")["fields"]["blocks_further_merge"],
        true
    );
}

#[test]
fn generator_burns_heat_only_at_four_per_heat_two_per_second() {
    let f = &entry("base:essence_generator")["fields"];
    assert_eq!(
        (
            f["energy_per_essence"].as_u64(),
            f["max_essence_per_s"].as_u64()
        ),
        (Some(4), Some(2))
    );
    // 10 炽：每秒至多 2 炽 = 8 能量；1 秒给 8000 毫单位，用掉 2 炽。
    let mut b = Burner::with_heat(10);
    assert_eq!(b.draw(100, 1_000), 8_000);
    assert_eq!(b.heat, 8);
}

#[test]
fn furnace_takes_four_seconds_at_ten_power_with_nine_slots() {
    let f = &entry("base:essence_furnace")["fields"];
    assert_eq!(
        (
            f["ms_per_item"].as_u64(),
            f["power_per_s"].as_u64(),
            f["feed_slots"].as_u64()
        ),
        (Some(4000), Some(10), Some(9))
    );
    assert_eq!(FEED_SLOTS, 9);
    let spec = Spectrum::new(&[(Essence::Rigid, 3), (Essence::Heat, 2)]);
    assert_eq!(dissolve_ms(&spec), 4_000);
    let mut furnace = Furnace::new(Port {
        node: 0,
        tier: 0,
        width: 1,
        seq: 0,
    });
    furnace.order(spec, 1);
    let grant: Vec<u64> = furnace.requests(0).iter().map(|r| r.demand).collect();
    assert_eq!(grant, [10]);
    furnace.step(0, &grant);
    furnace.step(4_000, &[]);
    assert_eq!((furnace.finished(), furnace.spent_milli()), (1, 40_000));
    assert_eq!(
        (
            furnace.tanks()[Essence::Rigid],
            furnace.tanks()[Essence::Heat]
        ),
        (3, 2)
    );
}

#[test]
fn feed_modes_and_filter() {
    assert_eq!(entry("base:feed_mode_switch")["fields"]["modes"][1], "skip");
    let mut ready = [false; FEED_SLOTS];
    ready[3] = true;
    ready[7] = true;
    // 顺序：指针在 1，空格就等；指针在 3 才投。
    assert_eq!(pick_slot(FeedMode::Sequential, 1, &ready), None);
    assert_eq!(pick_slot(FeedMode::Sequential, 3, &ready), Some(3));
    // 跳过：从 1 起找到 3；从 4 起找到 7；从 8 起绕回 3。
    assert_eq!(pick_slot(FeedMode::Skip, 1, &ready), Some(3));
    assert_eq!(pick_slot(FeedMode::Skip, 4, &ready), Some(7));
    assert_eq!(pick_slot(FeedMode::Skip, 8, &ready), Some(3));
    assert_eq!(pick_slot(FeedMode::Skip, 0, &[false; FEED_SLOTS]), None);
    assert!(filter_allows(None, "x"));
    assert!(filter_allows(Some(&["a", "b"]), "b"));
    assert!(!filter_allows(Some(&["a", "b"]), "c"));
}

#[test]
fn data_press_eight_for_one_at_most_twice() {
    assert_eq!(entry("base:data_press")["fields"]["items_per_sample"], 8);
    assert_eq!(entry("base:sample_supplement")["fields"]["max_per_item"], 2);
    let mut done = 0;
    assert_eq!(press_sample(7, &mut done), Err(MiscError::Short(1)));
    assert_eq!(press_sample(20, &mut done), Ok(8));
    assert_eq!(press_sample(8, &mut done), Ok(8));
    assert_eq!(done, 2);
    assert_eq!(press_sample(100, &mut done), Err(MiscError::OverLimit));
    assert_eq!(done, 2);
}

#[test]
fn water_vault_and_research() {
    assert_eq!(entry("base:constant_water_tank")["fields"]["ml_per_s"], 100);
    // 3 个罐 10 秒 = 3000；6 个罐只算 4 个：2.5 秒 = 1000。
    assert_eq!(water_ml(3, 10_000), 3_000);
    assert_eq!(water_ml(6, 2_500), 1_000);
    assert!(vault_joins(3));
    assert!(!vault_joins(4));
    assert_eq!((VAULT_MAX_BOXES, VAULT_SLOTS), (4, 27));
    let e = entry("base:freq_vault_harmony");
    assert_eq!(
        (
            e["fields"]["max_boxes_per_freq"].as_u64(),
            e["fields"]["shared_slots"].as_u64()
        ),
        (Some(4), Some(27))
    );
    let research = entry("base:research_knowledge_conv");
    let got: Vec<&str> = research["fields"]["unlocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        got,
        [
            "base:data_press",
            "base:freq_vault_harmony",
            "base:constant_water_tank"
        ]
    );
}

#[test]
fn node_core_raises_cap_and_regen_up_to_two() {
    // 底值 1000/5：1 个 +500/+3，2 个 +1000/+6，3 个仍按 2 个。
    for (n, cap, regen) in [(0, 1000, 5), (1, 1500, 8), (2, 2000, 11), (3, 2000, 11)] {
        let z = zone_with_cores(1000, 5, n);
        assert_eq!((z.cap, z.regen_per_s), (cap, regen));
    }
    let e = entry("base:node_core");
    assert_eq!(
        (
            e["fields"]["cap_delta"].as_u64(),
            e["fields"]["regen_delta"].as_u64(),
            e["tier"].as_u64()
        ),
        (Some(500), Some(3), Some(3))
    );
    assert!(can_place_core(true) && !can_place_core(false));
}

#[test]
fn relay_binding_range_and_limit() {
    let mut bound = 0;
    assert_eq!(relay_bind(true, 16, &mut bound), Ok(()));
    assert_eq!(relay_bind(true, 17, &mut bound), Err(MiscError::Refused));
    assert_eq!(relay_bind(false, 1, &mut bound), Err(MiscError::Refused));
    assert_eq!(relay_bind(true, 1, &mut bound), Ok(()));
    assert_eq!(relay_bind(true, 1, &mut bound), Err(MiscError::OverLimit));
    assert_eq!(bound, 2);
    let mut b = Binder::default();
    assert_eq!(b.pair(9), Err(MiscError::Refused));
    b.select(4, 2);
    assert_eq!(b.pair(9), Ok((4, 2, 9)));
    assert_eq!(b.pair(9), Err(MiscError::Refused));
}

#[test]
fn timed_arm_is_independent_of_time_slicing_and_mover_keeps_state() {
    assert!(TimedArm::new(0).is_none());
    let mut a = TimedArm::new(1_500).unwrap();
    assert_eq!((a.step(1_000), a.step(2_000)), (0, 2));
    let mut whole = TimedArm::new(1_500).unwrap();
    assert_eq!(whole.step(3_000), 2);
    let mut tiny = TimedArm::new(1_500).unwrap();
    assert_eq!((0..3_000).map(|_| tiny.step(1)).sum::<u64>(), 2);
    let mut m = Mover::new();
    assert_eq!(m.pick(vec![1, 2, 3]), Ok(()));
    assert_eq!(m.pick(vec![9]), Err(vec![9]));
    assert_eq!(m.put(), Some(vec![1, 2, 3]));
    assert_eq!(m.put(), None);
}

#[test]
fn replicator_doubles_spectrum_six_seconds_twenty_power() {
    let spec = Spectrum::new(&[(Essence::Rigid, 3), (Essence::Heat, 1)]);
    let c = replicate_cost(&spec);
    assert_eq!(
        (c[Essence::Rigid], c[Essence::Heat], c[Essence::Flow]),
        (6, 2, 0)
    );
    assert_eq!((REPLICATE_MS, REPLICATE_POWER), (6_000, 20));
    let f = &entry("base:replicator")["fields"];
    assert_eq!(
        (f["ms_per_item"].as_u64(), f["power_per_s"].as_u64()),
        (Some(6000), Some(20))
    );
}
