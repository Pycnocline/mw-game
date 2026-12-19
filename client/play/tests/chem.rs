#![cfg(feature = "factory")]
//! 抽水机放进世界，接上发电机后自己出水：只有脚下是水田才出，出多少由田的规则定。
mod common;
use common::{game_where, place_pump, run, water_in_tank};

#[test]
fn a_pump_over_a_water_field_fills_its_tank_by_the_field_rate() {
    let (mut g, _) = game_where(|f| f == Some("water"));
    let pump = place_pump(&mut g);
    // 25 秒游戏时间，两个半周期；每周期出田的基础产率上下（储量只降一点）。
    run(&mut g, 1_600);
    let water = water_in_tank(&mut g, pump);
    assert!(water >= 800, "水田上的抽水机应当出水，现在 {water} 毫升");
    assert!(water <= 4_000, "出口槽只有 4000 毫升");
}

#[test]
fn a_pump_over_no_field_or_another_fluid_runs_dry() {
    let (mut g, _) = game_where(|f| f != Some("water"));
    let pump = place_pump(&mut g);
    run(&mut g, 1_600);
    assert_eq!(water_in_tank(&mut g, pump), 0);
}
