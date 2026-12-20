//! 聚变环玩法验收：读分片，驱动 `power_fusion` 公开接口，并与 `fusion::Ring`、`Turbine` 交叉核对。
//! 期望值按 Issue 说明列手工推导（例如 800 × 90% = 720），不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_reactor::fusion::{Recipe, Ring, RingState, PLASMA_TURBINE, RINGS};
use mw_reactor::power_fusion::*;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-fusion/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].as_u64().unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("power-fusion").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 13);
}

#[test]
fn shard_numbers_match_description() {
    let s = shard();
    let want = [
        ("t5", 2_000_000, 2_200_000, 2_000),
        ("t6", 20_000_000, 22_000_000, 6_000),
        ("t7", 200_000_000, 220_000_000, 18_000),
    ];
    for (t, start, buf, up) in want {
        let id = format!("base:fusion_ring_controller_{t}");
        assert_eq!(num(&s, &id, "start_units"), start);
        assert_eq!(num(&s, &id, "buffer_units"), buf);
        assert_eq!(num(&s, &id, "upkeep_per_s"), up);
    }
    let t = "base:plasma_turbine_controller_t5";
    assert_eq!(num(&s, t, "port_width"), 2);
    assert_eq!(num(&s, t, "output_cap"), 4_860);
    assert_eq!(num(&s, t, "units_per_ml"), 800);
    assert_eq!(num(&s, t, "efficiency_pct"), 90);
    let e = s.entries.iter().find(|e| e.id == t).unwrap();
    assert_eq!(e.fields["recipes"][0]["energy_units"], 720);
}

#[test]
fn ring_table_matches_description_and_shard() {
    let s = shard();
    let want = [
        (5, 2_000_000, 2_200_000, 2_000),
        (6, 20_000_000, 22_000_000, 6_000),
        (7, 200_000_000, 220_000_000, 18_000),
    ];
    for (i, (tier, start, buf, up)) in want.into_iter().enumerate() {
        let r = RING_SPECS[i];
        assert_eq!(
            (r.tier, r.start_units, r.buffer_units, r.upkeep_per_s),
            (tier, start, buf, up)
        );
        assert_eq!(ring(r.id), Some(r));
        assert!(s.entries.iter().any(|e| e.id == r.id));
        // 与运行态的毫单位表一致。
        assert_eq!(RINGS[i].start_mu, start * 1_000);
        assert_eq!(RINGS[i].buffer_max_mu, buf * 1_000);
        assert_eq!(RINGS[i].upkeep, up);
    }
    assert!(ring("base:fusion_ring_controller_t8").is_none());
    for id in FEED_IDS
        .into_iter()
        .chain([HOT_PLASMA_ID, COOLED_PLASMA_ID, TURBINE_ID])
    {
        assert!(s.entries.iter().any(|e| e.id == id), "{id}");
    }
}

#[test]
fn ride_through_reserve() {
    // (2,200,000 - 2,000,000) / 2,000 = 100；(22M - 20M) / 6,000 = 333；(220M - 200M) / 18,000 = 1,111。
    assert_eq!(reserve_seconds(RING_SPECS[0]), 100);
    assert_eq!(reserve_seconds(RING_SPECS[1]), 333);
    assert_eq!(reserve_seconds(RING_SPECS[2]), 1_111);
    let mut r = Ring::new(
        0,
        Recipe {
            in_a_ml: 10,
            in_b_ml: 10,
            time_ms: 2_000,
            plasma_ml: 10,
        },
    );
    r.advance(500_000, 5_000, 0, 0);
    assert_eq!(r.reserve_seconds(), reserve_seconds(RING_SPECS[0]));
}

#[test]
fn first_charge_time_is_ceiling() {
    // 2,000,000 单位 ÷ 4,860 单位/秒 = 411.5226 秒，向上取整到 411,523 毫秒。
    assert_eq!(charge_ms(RING_SPECS[0], 4_860), Some(411_523));
    assert_eq!(charge_ms(RING_SPECS[0], 2_000_000), Some(1_000));
    assert_eq!(charge_ms(RING_SPECS[0], 0), None);
    let mut r = Ring::new(
        0,
        Recipe {
            in_a_ml: 10,
            in_b_ml: 10,
            time_ms: 2_000,
            plasma_ml: 10,
        },
    );
    assert_eq!(r.advance(411_522, 4_860, 0, 0).state, RingState::Charging);
    assert_eq!(r.advance(1, 4_860, 0, 0).state, RingState::Running);
}

#[test]
fn turbine_conversion_and_cap() {
    assert_eq!(turbine_units_per_ml(), 720);
    assert_eq!(turbine_output(5), 3_600);
    assert_eq!(turbine_output(6), 4_320);
    assert_eq!(turbine_output(7), 4_860); // 5,040 被上限截断
    assert_eq!(turbine_output(0), 0);
    assert_eq!(exhaust_ml(300), 300);
    assert_eq!((TURBINE_PORT_WIDTH, TURBINE_CAP), (2, 4_860));
    // 运行态涡轮一秒 5 毫升：3,600 单位 = 3,600,000 毫单位。
    let mut t = PLASMA_TURBINE.clone();
    assert_eq!(t.advance(1_000, 5), (3_600_000, 5));
}

#[test]
fn net_output_and_break_even() {
    // 一代环每秒 5 毫升等离子：3,600 - 2,000 = 1,600。
    assert_eq!(net_per_s(RING_SPECS[0], 5), 1_600);
    assert_eq!(net_per_s(RING_SPECS[0], 2), 1_440 - 2_000);
    assert_eq!(net_per_s(RING_SPECS[0], 0), -2_000);
    // 2,000 ÷ 720 = 2.78，至少 3 毫升/秒；二代 6,000 ÷ 720 = 8.33，至少 9。
    assert_eq!(break_even_plasma(RING_SPECS[0]), 3);
    assert_eq!(break_even_plasma(RING_SPECS[1]), 9);
    assert!(net_per_s(RING_SPECS[0], 3) > 0);
    assert!(net_per_s(RING_SPECS[0], 2) < 0);
}
