//! 终局结构件（后续）玩法验收：读分片、驱动物料与流量部分。期望值由登记册说明列手工推导；读数面板与燃料见 `_panels` 文件。

use mw_endgame::endgame_cls_structure_later::flow::*;
use mw_endgame::vault_tower::Tower;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "endgame-cls-structure-later";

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
    let prov: Vec<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["provisional"] == true)
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        prov,
        [
            "base:bulk_packer",
            "base:bulk_unpacker",
            "base:vault_flow_gate",
            "base:star_fuel_synthesizer"
        ]
    );
}

#[test]
fn shard_numbers_match_the_constants() {
    let f = |id: &str, k: &str| entry(id)["fields"][k].clone();
    assert_eq!(f("base:bulk_unpacker", "items_per_s"), UNPACK_PER_S);
    assert_eq!(f("base:bulk_packer", "default_enabled"), false);
    assert_eq!(f("base:resolver_output_sorter", "max_outputs"), MAX_OUTPUTS);
    assert_eq!(f("base:vault_flow_gate", "signal_max"), SIGNAL_MAX);
    assert_eq!(f("base:vault_signal_port", "signal_max"), SIGNAL_MAX);
    assert_eq!(f("base:resolver_medium_tank", "min_capacity_ml"), 100_000);
    assert_eq!(
        f("base:star_forge_cosmetic_console", "affects_numbers"),
        false
    );
}

#[test]
fn capsule_limits_total_and_kinds_by_tier() {
    assert!(Capsule::new(4).is_none() && Capsule::new(8).is_none());
    let mut c = Capsule::new(5).unwrap();
    assert_eq!(c.put(1, 4_000), 4_000);
    assert_eq!(c.put(2, 200), 96);
    assert_eq!(c.total(), 4_096);
    assert_eq!(c.put(3, 1), 0);
    let mut big = Capsule::new(7).unwrap();
    for k in 0..32 {
        assert_eq!(big.put(k, 1), 1);
    }
    assert_eq!(big.put(99, 1), 0, "第 33 种放不下");
    assert_eq!(big.put(5, 10), 10, "已有种类可以继续加");
    assert_eq!(big.total(), 42);
}

#[test]
fn packer_is_off_by_default_and_follows_its_order() {
    let mut p = Packer::default();
    let mut buf = vec![(1, 5), (2, 3), (3, 9)];
    let mut c = Capsule::new(5).unwrap();
    assert_eq!(p.pack(&mut buf, &mut c), 0);
    assert_eq!(buf.len(), 3);
    p.enabled = true;
    p.order = vec![2, 1];
    assert_eq!(p.pack(&mut buf, &mut c), 8);
    assert_eq!(c.items(), &[(2, 3), (1, 5)]);
    assert_eq!(buf, vec![(3, 9)]);
}

#[test]
fn unpacker_releases_64_per_second_by_kind_then_recycles() {
    let mut c = Capsule::new(5).unwrap();
    c.put(1, 100);
    c.put(2, 30);
    let mut u = Unpacker::default();
    assert_eq!(u.release(&mut c, 1_000), (vec![(1, 64)], false));
    assert_eq!(u.release(&mut c, 500), (vec![(1, 32)], false));
    // 还剩种类 1 的 4 件和种类 2 的 30 件：共 34 件，一秒放得完，随后回收。
    assert_eq!(u.release(&mut c, 1_000), (vec![(1, 4), (2, 30)], true));
    // 零头不丢：每毫秒 0.064 件，15 毫秒不足一件，16 毫秒出 1 件。
    let mut c = Capsule::new(5).unwrap();
    c.put(1, 10);
    let mut u = Unpacker::default();
    assert!(u.release(&mut c, 15).0.is_empty());
    assert_eq!(u.release(&mut c, 1).0, vec![(1, 1)]);
}

#[test]
fn flow_gate_is_linear_in_the_signal() {
    let max = 1_500;
    let got: Vec<u64> = [0u8, 1, 7, 8, 15, 20]
        .iter()
        .map(|&s| gate_limit(max, s))
        .collect();
    // 1,500 × s ÷ 15，信号超过 15 按 15。
    assert_eq!(got, [0, 100, 700, 800, 1_500, 1_500]);
    assert_eq!(gate_pass(1_000, max, 8), 800);
    assert_eq!(gate_pass(500, max, 8), 500);
    assert_eq!(gate_pass(1_000, max, 0), 0);
}

#[test]
fn tower_signal_follows_the_stored_ratio() {
    let cap = 1_500;
    let got: Vec<u8> = [0u64, 99, 100, 750, 1_499, 1_500]
        .iter()
        .map(|&s| tower_signal(s, cap))
        .collect();
    assert_eq!(got, [0, 0, 1, 7, 14, 15]);
    assert_eq!(tower_signal(1, 0), 0);
    let t = Tower::new(1, 500_000_000);
    assert_eq!(tower_signal(t.stored_units(), t.capacity()), 7);
}

#[test]
fn sorter_names_the_full_output_and_moves_nothing() {
    let outs = [
        Output {
            filter: vec![9],
            space: 10,
        },
        Output {
            filter: vec![8, 7],
            space: 3,
        },
    ];
    let ok = sort_batch(&outs, &[(9, 10), (8, 2), (7, 1)]).unwrap();
    assert_eq!(ok, vec![(0, 9, 10), (1, 8, 2), (1, 7, 1)]);
    assert_eq!(
        sort_batch(&outs, &[(9, 1), (8, 2), (7, 2)]),
        Err(Stall::Full { output: 1 })
    );
    assert_eq!(
        sort_batch(&outs, &[(5, 1)]),
        Err(Stall::Unrouted { item: 5 })
    );
}

#[test]
fn tanks_never_mix_fluids() {
    assert!(Tank::for_medium(99_999).is_none());
    let mut t = Tank::for_medium(100_000).unwrap();
    assert_eq!(t.fill(1, 95_000), Ok(95_000));
    assert_eq!(t.fill(1, 10_000), Ok(5_000));
    assert_eq!(t.fill(2, 1), Err(TankError::Mixed { held: 1 }));
    assert_eq!(t.take(100_000), 100_000);
    assert_eq!(t.fill(2, 100), Ok(100));
    assert_eq!(t.space_ml(), 99_900);
}

#[test]
fn shelf_reserves_cores_for_the_alloy_order() {
    let mut s = Shelf::default();
    for _ in 0..3 {
        s.deposit(7);
    }
    assert!(s.reserve(7) && s.reserve(7) && s.reserve(7));
    assert!(!s.reserve(7), "没有空闲的了");
    assert!(!s.withdraw(7), "已预留的取不回");
    s.deposit(7);
    assert!(s.withdraw(7));
    assert_eq!(s.counts(7), (3, 3));
}
