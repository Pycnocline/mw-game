//! 输电后期内容玩法验收：读分片，驱动 `power_grid_transmission_later`。
//! 期望值取自 Issue 说明列与线缆容量表（15、60、240、900…）手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_grid_transmission_later::*;
use std::collections::BTreeSet;

const GROUP: &str = "power-grid-transmission-later";

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn shard_text() -> String {
    data(&format!("shards/{GROUP}/shard.json"))
}

fn shard_ids() -> BTreeSet<String> {
    shard_text()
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
    assert_eq!(shard_ids().len(), 6);
    assert!(!shard_text().contains("provisional"));
}

#[test]
fn shard_flags_match_issue_table() {
    let t = shard_text();
    for needle in [
        "\"electrical_effect\": false",
        "\"overload_protection\": false",
        "\"one_way\": true",
        "\"creative_only\": true",
        "\"craftable\": false",
        "\"tier_max\": 7",
    ] {
        assert!(t.contains(needle), "{needle}");
    }
}

#[test]
fn support_changes_nothing() {
    for cap in [0, 15, 900, 81_000] {
        assert_eq!(support_capacity(cap), cap);
    }
}

#[test]
fn junction_sums_same_kind_wires() {
    // 1 级线容量 60：3 根并排 180；0 级线 15：4 根 60。
    assert_eq!(junction_capacity(&[1, 1, 1]), Some(180));
    assert_eq!(junction_capacity(&[0, 0, 0, 0]), Some(60));
    assert_eq!(junction_capacity(&[3]), Some(900));
    // 不同种、空、超级别都不是合法分线盒。
    assert_eq!(junction_capacity(&[1, 2]), None);
    assert_eq!(junction_capacity(&[]), None);
    assert_eq!(junction_capacity(&[8]), None);
}

#[test]
fn switch_cuts_segment_but_is_not_overload_protection() {
    let mut s = GridSwitch::new();
    assert!(s.is_closed());
    assert_eq!(s.pass(40, 60), 40);
    // 请求超过线缆容量：只截断到 60，开关仍接通，不会自动跳开。
    assert_eq!(s.pass(500, 60), 60);
    assert!(s.is_closed());
    s.set_closed(false);
    assert_eq!(s.pass(40, 60), 0);
    s.apply_signal(false);
    assert!(s.is_closed());
    s.apply_signal(true);
    assert_eq!(s.pass(40, 60), 0);
}

#[test]
fn diode_passes_forward_only_up_to_cable() {
    assert_eq!(diode_pass(30, 60, Flow::Forward), 30);
    assert_eq!(diode_pass(100, 60, Flow::Forward), 60);
    assert_eq!(diode_pass(30, 60, Flow::Reverse), 0);
}

#[test]
fn cutter_splits_a_run_of_cable() {
    assert_eq!(cut_segment(10, 4), Some((4, 6)));
    assert_eq!(cut_segment(10, 0), None);
    assert_eq!(cut_segment(10, 10), None);
    assert_eq!(cut_segment(1, 1), None);
}

#[test]
fn creative_source_only_works_in_creative_mode() {
    assert!(!creative_source_craftable());
    let mut c = CreativeSource::new(9, 500);
    assert_eq!(c.tier(), 7);
    assert_eq!(c.output(true), 500);
    assert_eq!(c.output(false), 0);
    c.set_tier(0);
    c.set_output(12);
    assert_eq!((c.tier(), c.output(true)), (0, 12));
}
