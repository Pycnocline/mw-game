//! 动能可再生发电玩法验收：读分片，驱动 `power_kinetic_renewables` 公开接口。
//! 期望值由登记册说明列手工推导。出力单位为厘单位（1 单位 = 100）。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_thermal::power_kinetic_renewables::*;
use mw_thermal::Wind;

const GROUP: &str = "power-kinetic-renewables";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/power-kinetic-renewables/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn num(id: &str, key: &str) -> f64 {
    let s = shard();
    let e = s.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[key].to_string().parse().unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let cov = coverage(&shard(), &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
}

#[test]
fn shard_numbers_match_rules() {
    for (id, rated, radius) in [
        ("base:blade_wood", 8.0, 4.0),
        ("base:blade_metal", 24.0, 6.0),
        ("base:blade_composite", 72.0, 8.0),
    ] {
        assert_eq!(num(id, "rated_units_s"), rated);
        assert_eq!(num(id, "clearance_radius"), radius);
        let b = blade_for(id).unwrap();
        assert_eq!((b.rated as f64, b.clearance_radius as f64), (rated, radius));
    }
    assert_eq!(num("base:geothermal_well_t1", "output_units_s"), 30.0);
    assert_eq!(num("base:geothermal_well_t1", "max_per_source"), 4.0);
}

#[test]
fn waterwheels_scale_per_flowing_cell_up_to_nine() {
    // 木水轮每格 0.5 单位/秒：3 格 1.5 单位 = 150 厘单位；额定 4.5 = 450。
    assert_eq!(waterwheel_output_cu("base:waterwheel_t0", 0), Some(0));
    assert_eq!(waterwheel_output_cu("base:waterwheel_t0", 3), Some(150));
    assert_eq!(waterwheel_rated_cu("base:waterwheel_t0"), Some(450));
    // 金属水轮每格 1.5：4 格 6 单位 = 600；额定 13.5 = 1350。
    assert_eq!(waterwheel_output_cu("base:waterwheel_t1", 4), Some(600));
    assert_eq!(waterwheel_rated_cu("base:waterwheel_t1"), Some(1350));
    // 超过 9 格不再增加。
    assert_eq!(waterwheel_output_cu("base:waterwheel_t1", 12), Some(1350));
    assert_eq!(waterwheel_output_cu("base:waterwheel_t2", 3), None);
    assert_eq!(num("base:waterwheel_t0", "rated_units_s"), 4.5);
    assert_eq!(num("base:waterwheel_t1", "rated_units_s"), 13.5);
}

#[test]
fn geothermal_needs_heat_source_and_caps_four_per_source() {
    assert!(!can_build_geothermal(false, 0));
    for existing in 0..4 {
        assert!(can_build_geothermal(true, existing), "{existing}");
    }
    assert!(!can_build_geothermal(true, 4));
    assert!(!can_build_geothermal(true, 9));
    // 固定 30 单位/秒 = 3000 厘单位；4 口 12000，第 5 口不计。
    assert_eq!(geothermal_total_cu(1), 3_000);
    assert_eq!(geothermal_total_cu(4), 12_000);
    assert_eq!(geothermal_total_cu(5), 12_000);
}

#[test]
fn blade_rated_output_at_reference_site() {
    // 海拔 30 格、无遮挡、常风：额定出力原样输出（单位 × 100）。
    for (id, rated) in [
        ("base:blade_wood", 8),
        ("base:blade_metal", 24),
        ("base:blade_composite", 72),
    ] {
        assert_eq!(
            wind_hub_output_cu(id, 30, 0, Wind::Normal),
            Some(rated * 100),
            "{id}"
        );
    }
    assert_eq!(
        wind_hub_output_cu("base:blade_stone", 30, 0, Wind::Normal),
        None
    );
}

#[test]
fn wind_height_obstruction_and_weather_scale_output() {
    let id = "base:blade_metal";
    // 微风为常风的 60%：2400 × 0.6。
    assert_eq!(wind_hub_output_cu(id, 30, 0, Wind::Calm), Some(1_440));
    // 海平面高度系数 0.4，海拔 30 格 1.0；遮挡一半减半。
    assert_eq!(wind_hub_output_cu(id, 0, 0, Wind::Normal), Some(960));
    assert_eq!(wind_hub_output_cu(id, 30, 50, Wind::Normal), Some(1_200));
    // 全被遮挡则无出力。
    assert_eq!(wind_hub_output_cu(id, 30, 100, Wind::Normal), Some(0));
    // 大风最多到额定的 125%。
    assert_eq!(wind_hub_output_cu(id, 30, 0, Wind::Gale), Some(3_000));
    // 更高叶片同条件下出力更大，风机能级随叶片。
    assert!(
        wind_hub_output_cu("base:blade_composite", 30, 0, Wind::Normal)
            > wind_hub_output_cu("base:blade_wood", 30, 0, Wind::Normal)
    );
    assert_eq!(BLADES.map(|b| b.tier), [0, 1, 2]);
}
