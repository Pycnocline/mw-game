//! 抽水蓄能内容玩法验收：读分片，驱动 `power_pumped_storage`。
//! 期望值取自 Issue 说明列（耗 90 存 72、取 100 出 90 等）并手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_gridstore::power_pumped_storage::*;
use mw_gridstore::HeadPolicy;
use std::collections::BTreeSet;

const GROUP: &str = "power-pumped-storage";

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

fn station(ids: &[&str], water: u64) -> mw_gridstore::Station {
    // 最大水量 100、高差 10：最大储能 100 × 10 × 9 = 9,000 单位。
    let mut s = build_station(ids, 100, 10, HeadPolicy::Recompute).unwrap();
    s.set_water(water);
    s
}

#[test]
fn shard_covers_plan_exactly() {
    assert_eq!(shard_ids(), plan_ids());
    assert_eq!(shard_ids().len(), 6);
}

#[test]
fn unit_table_matches_issue() {
    let p = unit_for_id("base:pump_unit_t2").unwrap();
    let t = unit_for_id("base:turbine_unit_t2").unwrap();
    let lp = unit_for_id("pump_unit_large_t4").unwrap();
    let lt = unit_for_id("turbine_unit_large_t4").unwrap();
    assert_eq!((p.port_cap, p.efficiency_pct, p.pump), (90, 80, true));
    assert_eq!((t.port_cap, t.efficiency_pct, t.pump), (90, 90, false));
    assert_eq!((lp.port_cap, lp.efficiency_pct), (810, 85));
    assert_eq!((lt.port_cap, lt.efficiency_pct), (810, 92));
    assert!(unit_for_id("base:reservoir_gauge").is_none());
    assert_eq!(pump_stored(&p, 90), 72);
    assert_eq!(turbine_output(&t, 100), 90);
}

#[test]
fn pump_draws_90_and_stores_72_per_second() {
    let mut s = station(&["pump_unit_t2"], 0);
    let step = s.advance(1_000, 90, 0);
    assert_eq!(step.drawn_mu, 90_000);
    assert_eq!(step.stored_delta_mu, 72_000);
    assert_eq!(s.stored_mu(), 72_000);
}

#[test]
fn turbine_takes_100_and_outputs_90_per_second() {
    let mut s = station(&["turbine_unit_t2"], 50); // 储能 4,500 单位
    assert_eq!(s.stored_units(), 4_500);
    let step = s.advance(1_000, 0, 90);
    assert_eq!(step.delivered_mu, 90_000);
    assert_eq!(step.stored_delta_mu, -100_000);
    assert_eq!(s.stored_mu(), 4_500_000 - 100_000);
}

#[test]
fn large_units_follow_their_port_and_efficiency() {
    let mut s = station(&["pump_unit_large_t4"], 0);
    let up = s.advance(1_000, 810, 0);
    assert_eq!(up.drawn_mu, 810_000);
    assert_eq!(up.stored_delta_mu, 688_500); // 810 × 85%
    let mut s = station(&["turbine_unit_large_t4"], 50);
    let down = s.advance(1_000, 0, 810);
    assert_eq!(down.delivered_mu, 810_000);
    // 810 / 0.92 = 880.43 单位，允许 1 毫单位的取整差。
    assert!(
        (-880_435..=-880_434).contains(&down.stored_delta_mu),
        "{down:?}"
    );
    // 超过口上限的请求被截断。
    let mut s = station(&["pump_unit_t2"], 0);
    assert_eq!(s.advance(1_000, 500, 0).drawn_mu, 90_000);
}

#[test]
fn gauge_shows_water_head_and_storage() {
    let s = station(&["pump_unit_t2"], 50);
    let g = read_gauge(&s, 10);
    assert_eq!((g.water, g.head), (50, 10));
    assert_eq!((g.stored_units, g.max_units), (4_500, 9_000));
    assert_eq!(s.round_trip_permille(), 0); // 只有抽水机组，没有往返
    let both = station(&["pump_unit_t2", "turbine_unit_t2"], 0);
    assert_eq!(both.round_trip_permille(), 720); // 80% × 90%
    assert!(build_station(&["reservoir_gauge"], 100, 10, HeadPolicy::Recompute).is_none());
}
