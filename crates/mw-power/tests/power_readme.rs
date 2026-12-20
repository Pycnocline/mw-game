//! 宽 1 能量口玩法验收：读分片，驱动 `power_readme` 公开接口。
//! 期望值按“10 单位/秒起每级乘 3”手工列出，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_power::power_readme::{connect, parse_port_id, PortError, PortSpec};

const RATED: [u64; 7] = [30, 90, 270, 810, 2_430, 7_290, 21_870];

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-readme/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-readme").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 7);
}

#[test]
fn every_entry_limit_is_rated_power_times_width() {
    for e in shard().entries {
        let spec = parse_port_id(&e.id).unwrap();
        let tier = e.tier.unwrap();
        assert_eq!(spec.tier, tier, "{}", e.id);
        assert_eq!(e.fields["width"], 1, "{}", e.id);
        assert_eq!(spec.limit(), RATED[usize::from(tier) - 1], "{}", e.id);
        assert!(!e.provisional, "{}", e.id);
    }
}

#[test]
fn port_object_carries_the_same_capacity() {
    let spec = parse_port_id("base:energy_port_t3_w1").unwrap();
    assert_eq!(spec.to_port(5, 9).capacity(), 270);
}

#[test]
fn only_one_segment_of_matching_tier() {
    let spec = PortSpec { tier: 2, width: 1 };
    assert_eq!(connect(&spec, &[]), Ok(2));
    assert_eq!(connect(&spec, &[2]), Ok(2));
    assert_eq!(connect(&spec, &[2, 2]), Err(PortError::TooManySegments));
    assert_eq!(connect(&spec, &[3]), Err(PortError::TierMismatch));
}

#[test]
fn ids_outside_the_group_are_rejected() {
    assert!(parse_port_id("base:energy_port_t0_w1").is_none());
    assert!(parse_port_id("base:energy_port_t8_w1").is_none());
    assert!(parse_port_id("base:busbar_t4").is_none());
}
