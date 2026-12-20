//! 远距离输电玩法验收：读分片，驱动 `power_long_range_transmission`。
//! 期望值取自 Issue 说明列与“额定功率 10 起每级乘 3”手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_long_range_transmission::*;
use mw_gridstore::BusLimit;
use std::collections::BTreeSet;

const GROUP: &str = "power-long-range-transmission";
// 1 至 7 级额定功率。
const RATED: [u64; 7] = [30, 90, 270, 810, 2_430, 7_290, 21_870];

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_ids() -> BTreeSet<String> {
    data(&format!("shards/{GROUP}/shard.json"))
        .split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids() -> BTreeSet<String> {
    let plan = data("shard-plan.json");
    let rest = &plan[plan.find(&format!("\"{GROUP}\"")).unwrap()..];
    let list = &rest[rest.find('[').unwrap()..rest.find(']').unwrap()];
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    assert_eq!(shard_ids(), plan_ids());
    assert_eq!(shard_ids().len(), 28);
}

#[test]
fn wide_ports_limit_is_rated_times_width() {
    for t in 1..=7usize {
        for w in [2u64, 4] {
            let id = format!("base:energy_port_t{t}_w{w}");
            assert_eq!(wide_port_limit(&id), Some(RATED[t - 1] * w), "{id}");
        }
    }
    assert_eq!(wide_port_limit("base:energy_port_t1_w1"), None);
    assert_eq!(wide_port_limit("base:energy_port_t8_w2"), None);
    assert_eq!(wide_port_limit("base:energy_port_t3_w3"), None);
}

#[test]
fn busbar_capacities_do_not_depend_on_tier() {
    assert_eq!(busbar_limit("base:busbar_t4"), Some(3_000));
    assert_eq!(busbar_limit("base:busbar_t6"), Some(30_000));
    assert_eq!(busbar_limit("base:busbar_t7"), Some(300_000));
    assert_eq!(busbar_limit("base:busbar_t5"), None);
    assert_eq!(busbar_limit("base:busbar_terminal_t4"), None);
}

#[test]
fn terminal_segment_side_is_rated_times_four() {
    for t in 1..=7usize {
        let id = format!("busbar_terminal_t{t}");
        assert_eq!(terminal_limit(&id), Some(RATED[t - 1] * 4), "{id}");
    }
    assert_eq!(terminal_limit("busbar_terminal_t0"), None);
    assert_eq!(terminal_limit("busbar_terminal_t8"), None);
}

#[test]
fn bus_link_is_capped_by_the_smallest_of_three() {
    // 端站 4 级 3,240 / 端站 3 级 1,080 / 一级母线 3,000：最小为 1,080。
    let r = bus_link(
        "busbar_terminal_t4",
        "busbar_terminal_t3",
        "busbar_t4",
        &[600, 600, 400],
    )
    .unwrap();
    assert_eq!(r.granted, vec![600, 0, 400]);
    assert_eq!(r.bus_used, 1_000);
    assert_eq!(r.limit, BusLimit::TerminalB);
    // 两端 6 级 29,160，母线仍是一级 3,000：母线限流。
    let r = bus_link(
        "busbar_terminal_t6",
        "busbar_terminal_t6",
        "busbar_t4",
        &[2_000, 2_000],
    )
    .unwrap();
    assert_eq!(r.granted, vec![2_000, 0]);
    assert_eq!(r.limit, BusLimit::Bus);
    assert!(bus_link(
        "busbar_terminal_t9",
        "busbar_terminal_t6",
        "busbar_t4",
        &[1]
    )
    .is_none());
}

#[test]
fn relay_span_is_at_most_64() {
    assert_eq!(parse_relay("base:busbar_relay_t4"), Some(1));
    assert_eq!(parse_relay("base:busbar_relay_t6"), Some(2));
    assert_eq!(parse_relay("base:busbar_relay_t7"), Some(3));
    assert_eq!(parse_relay("base:busbar_relay_t5"), None);
    assert!(relay_span_ok(1) && relay_span_ok(64));
    assert!(!relay_span_ok(0) && !relay_span_ok(65));
}

#[test]
fn remote_pair_pays_upkeep_on_both_ends() {
    // 发送端余量 1,000，接收端需求 500：送 500，发送端扣 700，接收端自耗 200。
    let r = remote_pair(1_000, 500);
    assert_eq!((r.delivered, r.a_draw, r.b_upkeep), (500, 700, 200));
    // 余量只有 150，不够付自耗：什么都送不出。
    let r = remote_pair(150, 500);
    assert_eq!(r.delivered, 0);
    // 容量 10,000 封顶。
    let r = remote_pair(50_000, 20_000);
    assert_eq!(r.delivered, 10_000);
    assert!(r.waiting.is_some());
}
