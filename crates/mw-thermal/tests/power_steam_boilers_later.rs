//! 蒸汽锅炉后期内容玩法验收：读分片，驱动 `power_steam_boilers_later`。
//! 期望值取自 Issue 说明列（4 毫升换 1 单位、额定 30/90、罐 10,000 毫升）并手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_thermal::power_steam_boilers_later::*;

const GROUP: &str = "power-steam-boilers-later";

fn shard() -> Shard {
    let path = format!(
        "{}/../mw-content/data/shards/{GROUP}/shard.json",
        env!("CARGO_MANIFEST_DIR")
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(s: &Shard, id: &str, key: &str) -> u64 {
    s.entries.iter().find(|e| e.id == id).unwrap().fields[key]
        .as_u64()
        .unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    // 手摇发电机 `hand_crank_t0` 已由 `power-hand-crank` 分组登记，计划里的 10 项在本分片只有 9 项。
    assert_eq!(cov.missing, ["base:hand_crank_t0"]);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 10 - 1);
}

#[test]
fn shard_numbers_and_provisional_flags() {
    let s = shard();
    assert_eq!(num(&s, "base:steam_engine_t1", "rated_units_s"), 30);
    assert_eq!(num(&s, "base:steam_engine_t2", "rated_units_s"), 90);
    assert_eq!(num(&s, "base:steam_engine_t1", "steam_ml_per_unit"), 4);
    assert_eq!(num(&s, "base:steam_engine_t2", "steam_ml_per_unit"), 4);
    assert_eq!(num(&s, "base:steam_tank_t0", "initial_capacity_ml"), 10_000);
    assert_eq!(
        num(
            &s,
            "base:boiler_firebox_liquid_t2",
            "steam_ml_s_at_full_heat"
        ),
        60
    );
    let mut prov: Vec<&str> = s
        .entries
        .iter()
        .filter(|e| e.provisional)
        .map(|e| e.id.as_str())
        .collect();
    prov.sort();
    assert_eq!(prov, ["base:solar_still_t0", "base:water_pump_t0"]);
}

#[test]
fn engines_rated_by_id() {
    assert_eq!(engine_rated("base:steam_engine_t1"), Some(30));
    assert_eq!(engine_rated("steam_engine_t2"), Some(90));
    assert_eq!(engine_rated("steam_engine_t0"), None);
}

#[test]
fn medium_engine_four_ml_per_unit_capped_at_30() {
    let mut e = Engine::new(30);
    // 1 秒、负载 50 被额定 30 截断：30,000 毫单位，用汽 30×4 = 120 毫升。
    assert_eq!(e.advance(1_000, 50, 10_000), (30_000, 120));
    // 蒸汽不足：只有 20 毫升 = 5 单位。
    assert_eq!(e.advance(1_000, 30, 20), (5_000, 20));
}

#[test]
fn large_engine_runs_ninety_and_keeps_partial_ml() {
    let mut e = Engine::new(90);
    assert_eq!(e.advance(1_000, 90, 10_000), (90_000, 360));
    // 1 毫秒、负载 1：需要 1 毫单位，取整用 1 毫升（250 毫单位），余 249 留作机内余量。
    let mut f = Engine::new(90);
    assert_eq!(f.advance(1, 1, 5), (1, 1));
    // 余量继续可用：再 249 毫秒负载 1 无需新蒸汽。
    assert_eq!(f.advance(249, 1, 0), (249, 0));
}

#[test]
fn tank_holds_ten_thousand_ml() {
    let mut t = SteamTank::new();
    assert_eq!(t.capacity(), 10_000);
    assert_eq!(t.fill(7_000), 7_000);
    assert_eq!(t.fill(5_000), 3_000); // 只能再装 3,000
    assert_eq!(t.stored(), 10_000);
    assert_eq!(t.draw(4_000), 4_000);
    assert_eq!(t.draw(99_999), 6_000);
}

#[test]
fn relief_valve_vents_only_when_open_and_is_not_a_safety_device() {
    let mut t = SteamTank::new();
    t.fill(10_000);
    // 关着：不放。罐满也不会自动开。
    assert_eq!(t.vent(false, 500, 10_000), 0);
    assert_eq!(t.stored(), 10_000);
    // 开着：假设速率 500 毫升/秒，2 秒放 1,000。
    assert_eq!(t.vent(true, 500, 2_000), 1_000);
    assert_eq!(t.stored(), 9_000);
    // 放空时只放剩下的。
    assert_eq!(t.vent(true, 100_000, 1_000), 9_000);
    assert_eq!(t.stored(), 0);
}

#[test]
fn pump_keeps_fraction_between_steps_and_stops_when_full() {
    // 假设速率 3 毫升/秒：每 100 毫秒 0.3 毫升，10 步合计 3 毫升。
    let mut p = WaterPump::new(3);
    let total: u64 = (0..10).map(|_| p.advance(100, 100)).sum();
    assert_eq!(total, 3);
    // 目标只剩 2 毫升空间：抽 2，不丢零头也不超出。
    let mut q = WaterPump::new(10);
    assert_eq!(q.advance(1_000, 2), 2);
}

#[test]
fn liquid_firebox_uses_unified_heat_table() {
    // 轻油热值 600，液体按 ×10：100 毫升 = 600,000 毫热。
    assert_eq!(liquid_firebox_mheat("base:light_oil", 100), Some(600_000));
    // 木柴是固体，液体火箱不烧。
    assert_eq!(liquid_firebox_mheat("firewood", 10), None);
    assert_eq!(liquid_firebox_mheat("nothing", 10), None);
}

#[test]
fn solar_still_works_only_by_day() {
    // 一天 1,200,000 毫秒，前 720,000 为白天。
    assert!(still_running(0));
    assert!(still_running(719_999));
    assert!(!still_running(720_000));
    assert!(!still_running(1_199_999));
    assert!(still_running(1_200_000));
    assert_eq!(still_daylight_ms(0, 1_200_000), 720_000);
    assert_eq!(still_daylight_ms(600_000, 1_300_000), 120_000 + 100_000);
    assert_eq!(still_daylight_ms(800_000, 1_000_000), 0);
    // 假设速率 5 毫升/秒，整天 720 秒 = 3,600 毫升。
    assert_eq!(still_output_ml(5, 0, 1_200_000), 3_600);
}

#[test]
fn hand_crank_powers_tier_zero_only() {
    assert!(hand_crank_can_power(0));
    assert!(!hand_crank_can_power(1));
    // 假设输出 10 单位/秒、转 3 秒：30,000 毫单位。
    assert_eq!(hand_crank_energy_mu(10, 3_000), 30_000);
}
