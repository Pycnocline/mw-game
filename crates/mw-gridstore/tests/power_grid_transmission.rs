//! 变压器与电网扫描仪玩法验收：读分片，驱动 `power_grid_transmission`。
//! 期望值按“额定功率 10 起每级乘 3”与说明列手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_grid_transmission::*;
use std::collections::BTreeSet;

const GROUP: &str = "power-grid-transmission";
// 额定功率：0 级 10，每级乘 3。
const RATED: [u64; 8] = [10, 30, 90, 270, 810, 2_430, 7_290, 21_870];

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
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
    let start = plan.find(&format!("\"{GROUP}\"")).unwrap();
    let rest = &plan[start..];
    let open = rest.find('[').unwrap();
    let close = rest.find(']').unwrap();
    quoted(&rest[open..close]).into_iter().collect()
}

#[test]
fn shard_covers_plan_exactly() {
    assert_eq!(shard_ids(), plan_ids());
    assert_eq!(shard_ids().len(), 11);
}

#[test]
fn transformer_ties_two_adjacent_tiers_with_high_rated_capacity() {
    for t in 1..=7u8 {
        let s = parse_transformer_id(&format!("base:transformer_t{t}")).unwrap();
        assert_eq!((s.high_tier, s.low_tier()), (t, t - 1));
        assert_eq!(s.capacity(), RATED[usize::from(t)], "tier {t}");
        assert_eq!(s.high_port_cap(), RATED[usize::from(t)]);
        assert_eq!(s.low_port_cap(), RATED[usize::from(t) - 1] * 4);
    }
}

#[test]
fn transformer_is_lossless_and_symmetric() {
    let s = parse_transformer_id("base:transformer_t3").unwrap(); // 容量 270
    for dir in [Direction::HighToLow, Direction::LowToHigh] {
        assert_eq!(s.pass(100, dir), 100);
        assert_eq!(s.pass(270, dir), 270);
        assert_eq!(s.pass(400, dir), 270);
        assert_eq!(s.pass(0, dir), 0);
    }
}

#[test]
fn only_transformer_ids_parse() {
    assert!(parse_transformer_id("base:transformer_t0").is_none());
    assert!(parse_transformer_id("base:transformer_t8").is_none());
    assert!(parse_transformer_id("base:grid_scanner").is_none());
}

#[test]
fn scanner_points_at_the_most_loaded_cable() {
    let c = |used, capacity| CableReading { used, capacity };
    // 负载率 50%、90%、90%、空容量：取第一个 90%。
    let cables = [c(30, 60), c(54, 60), c(216, 240), c(5, 0)];
    assert_eq!(bottleneck(&cables), Some(1));
    assert_eq!(bottleneck(&[]), None);
    assert_eq!(bottleneck(&[c(0, 0)]), None);
    assert_eq!(bottleneck(&[c(0, 15), c(0, 60)]), Some(0));
    assert_eq!(segment_rated(2), 90);
}
