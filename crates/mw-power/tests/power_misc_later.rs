//! 杂项电力后期内容玩法验收：读分片，驱动 `power_misc_later`。
//! 期望值取自 Issue 说明列并手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_power::power_misc_later::*;

const GROUP: &str = "power-misc-later";

fn shard() -> Shard {
    let path = format!(
        "{}/../mw-content/data/shards/{GROUP}/shard.json",
        env!("CARGO_MANIFEST_DIR")
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

macro_rules! field {
    ($s:expr, $id:expr, $key:expr) => {
        $s.entries.iter().find(|e| e.id == $id).unwrap().fields[$key].clone()
    };
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 28);
}

#[test]
fn shard_numbers_match_issue_table() {
    let s = shard();
    let n = |id: &str, k: &str| field!(s, id, k).as_u64().unwrap();
    assert_eq!(n("base:gas_generator_t2", "output_cap_units_per_s"), 90);
    assert_eq!(
        n("base:semifluid_generator_t1", "output_cap_units_per_s"),
        30
    );
    assert_eq!(n("base:semifluid_generator_t1", "efficiency_permille"), 550);
    assert_eq!(n("base:solar_panel_t4", "peak_units_per_s"), 384);
    assert_eq!(n("base:solar_panel_t5", "peak_units_per_s"), 1_536);
    assert_eq!(n("base:pump_unit_large_t6", "port_cap_units_per_s"), 7_290);
    assert_eq!(
        n("base:turbine_unit_large_t6", "port_cap_units_per_s"),
        7_290
    );
    assert_eq!(n("base:pump_unit_large_t6", "efficiency_pct"), 87);
    assert_eq!(n("base:turbine_unit_large_t6", "efficiency_pct"), 93);
    assert_eq!(n("base:steam_superheated", "normal_steam_per_ml"), 2);
    assert_eq!(n("base:chamber_oxidizer_port_t3", "output_bonus_pct"), 50);
    // 待定的数值都留空。
    assert!(field!(s, "base:fuel_salt", "units_per_ml").is_null());
    assert!(field!(s, "base:biomass_slurry", "heat").is_null());
    assert!(field!(s, "base:solar_boiler_t0", "steam_ml_per_s").is_null());
}

#[test]
fn provisional_flags_follow_pending_numbers() {
    let s = shard();
    let mut prov: Vec<&str> = s
        .entries
        .iter()
        .filter(|e| e.provisional)
        .map(|e| e.id.as_str())
        .collect();
    prov.sort();
    assert_eq!(
        prov,
        [
            "base:biomass_slurry",
            "base:chamber_oxidizer_port_t3",
            "base:fuel_salt",
            "base:solar_boiler_t0",
            "base:steam_superheated",
            "base:steam_superheater_t3",
        ]
    );
}

#[test]
fn panel_recipes_use_four_lower_panels_and_a_board() {
    let s = shard();
    for (id, low, board) in [
        (
            "base:solar_panel_t4",
            "base:solar_panel_t3",
            "base:control_board_t4",
        ),
        (
            "base:solar_panel_t5",
            "base:solar_panel_t4",
            "base:control_board_t5",
        ),
    ] {
        let r = field!(s, id, "recipes");
        let inp = &r[0]["inputs"];
        assert_eq!(inp[0][0].as_str(), Some(low));
        assert_eq!(inp[0][1].as_u64(), Some(4));
        assert_eq!(inp[1][0].as_str(), Some(board));
        assert_eq!(inp[1][1].as_u64(), Some(1));
        assert_eq!(r[0]["outputs"][0][0].as_str(), Some(id));
    }
}

#[test]
fn generators_cap_and_efficiency() {
    let gas = generator_spec("base:gas_generator_t2").unwrap();
    assert_eq!(gas.cap, 90);
    assert_eq!(gas.output(200), None); // 效率未给出，不猜
    let semi = generator_spec("semifluid_generator_t1").unwrap();
    // 输入热 40 → 40 × 55% = 22；输入热 100 → 55，被上限 30 截断。
    assert_eq!(semi.output(40), Some(22));
    assert_eq!(semi.output(100), Some(30));
    assert_eq!(generator_spec("generator"), None);
}

#[test]
fn solar_panels_quadruple_each_level() {
    assert_eq!(solar_peak_later("base:solar_panel_t4"), Some(384));
    assert_eq!(solar_peak_later("solar_panel_t5"), Some(1_536));
    assert_eq!(solar_peak_later("solar_panel_t6"), None);
    // 三级 96 → 四级 96×4 = 384 → 五级 384×4 = 1,536。
    assert_eq!(mw_power::power_misc::solar_peak("solar_panel_t3"), Some(96));
    assert_eq!(96 * mw_power::power_misc::PANELS_PER_UPGRADE as u64, 384);
    assert!(solar_exposed(0) && !solar_exposed(1));
}

#[test]
fn solar_boiler_scale_and_descale() {
    let mut b = SolarBoiler::new();
    // 假设满效率 60 毫升/秒，白天 10 秒 = 600；水垢后保持 70% = 420。
    assert_eq!(b.output_ml(60, 10_000, 1000), 600);
    b.add_scale(3);
    assert_eq!(b.scale(), 3);
    assert_eq!(b.output_ml(60, 10_000, 700), 420);
    // 夜里（白天 0 毫秒）为 0。
    assert_eq!(b.output_ml(60, 0, 1000), 0);
    b.descale();
    assert_eq!(b.scale(), 0);
}

#[test]
fn superheated_steam_counts_double() {
    assert_eq!(normal_steam_equivalent_ml(500), 1_000);
    assert_eq!(normal_steam_equivalent_ml(0), 0);
}

#[test]
fn oxidizer_adds_half_only_with_oxygen() {
    assert_eq!(oxidizer_output(90, true), 135);
    assert_eq!(oxidizer_output(91, true), 136); // 加 45（向下取整）
    assert_eq!(oxidizer_output(90, false), 90);
}

#[test]
fn large_units_ports_and_round_trip() {
    let pump = large_unit("base:pump_unit_large_t6").unwrap();
    let turbine = large_unit("turbine_unit_large_t6").unwrap();
    assert_eq!((pump.port_cap, turbine.port_cap), (7_290, 7_290));
    assert_eq!(pump.convert(1_000), 870);
    assert_eq!(turbine.convert(1_000), 930);
    // 10,000 → 抽水 8,700 → 发电 8,091。
    assert_eq!(round_trip_units(10_000), 8_091);
    assert_eq!(large_unit("pump_unit_large_t5"), None);
}

#[test]
fn reservoir_head_and_dam_surface() {
    assert_eq!(head_blocks(120, 70), 50);
    assert_eq!(head_blocks(70, 120), 0);
    // 水面只显示，不会漫过坝顶。
    assert_eq!(displayed_surface(130, 125), 125);
    assert_eq!(displayed_surface(110, 125), 110);
    assert!(geothermal_well_site_ok(true) && !geothermal_well_site_ok(false));
}

#[test]
fn rotor_swap_is_instant_and_wear_halves_efficiency() {
    let mut m = RotorMount::new();
    assert_eq!(m.replace(Rotor::new(1_000)), None);
    let old = m.replace(Rotor::new(5_000)).unwrap();
    assert_eq!(old.remaining_ms(), 1_000);
    assert_eq!(m.rotor().unwrap().remaining_ms(), 5_000);
    let worn = Rotor::new(0);
    assert!(worn.worn());
    assert_eq!(worn.peak_permille(800), 400);
    assert_eq!(Rotor::new(1).peak_permille(800), 800);
}

#[test]
fn feeder_swaps_at_the_exact_moment_and_keeps_running() {
    let mut m = RotorMount::new();
    m.replace(Rotor::new(1_000));
    let mut stock = 2;
    // 运行 2,500 毫秒，新叶轮寿命 1,000：第 1,000 毫秒换第一个，第 2,000 毫秒换第二个，剩 500 在第二个上。
    let rep = m.run(2_500, true, &mut stock, 1_000);
    assert_eq!(
        rep,
        RunReport {
            worn_ms: 0,
            swaps: 2
        }
    );
    assert_eq!(stock, 0);
    assert_eq!(m.rotor().unwrap().remaining_ms(), 500);
    // 再运行 1,000：500 用完后没有库存，剩 500 毫秒以磨损状态运行。
    let rep = m.run(1_000, true, &mut stock, 1_000);
    assert_eq!(
        rep,
        RunReport {
            worn_ms: 500,
            swaps: 0
        }
    );
    assert!(m.rotor().unwrap().worn());
}

#[test]
fn without_feeder_rotor_wears_but_machine_runs_on() {
    let mut m = RotorMount::new();
    m.replace(Rotor::new(1_000));
    let mut stock = 5;
    let rep = m.run(1_800, false, &mut stock, 1_000);
    assert_eq!(
        rep,
        RunReport {
            worn_ms: 800,
            swaps: 0
        }
    );
    assert_eq!(stock, 5);
    // 没有叶轮的座不记磨损。
    let mut empty = RotorMount::new();
    assert_eq!(
        empty.run(500, true, &mut stock, 1_000),
        RunReport::default()
    );
}

#[test]
fn salt_processor_never_creates_matter() {
    // 假设比例：50% 回成燃料盐、30% 分成增殖盐。
    assert_eq!(process_spent_salt(1_000, 500, 300), Some((500, 300)));
    assert_eq!(process_spent_salt(1_000, 600, 500), None);
    assert_eq!(process_spent_salt(7, 500, 500), Some((3, 3))); // 向下取整
    assert!(!spent_salt_can_vent());
}

#[test]
fn spent_pellet_and_small_parts() {
    assert!(pellet_is_spent(4, 5));
    assert!(!pellet_is_spent(5, 5));
    assert_eq!(tower_height(10, 6), 16);
    let w = weather_signals(1_500, true, 12);
    assert_eq!((w.sun_permille, w.raining, w.wind), (1_000, true, 12));
}
