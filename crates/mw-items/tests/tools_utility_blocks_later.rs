//! 实用方块后期组玩法验收：读分片，驱动 `tools_utility_blocks_later`。
//! 期望值取自说明列（27 格、32 格、每秒 2 格与 8 格、半径 4、弹起 6 格）并手工推导。

use mw_items::tools_utility_blocks_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read("shards/tools-utility-blocks-later/shard.json")["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["tools-utility-blocks-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read("shards/tools-utility-blocks-later/shard.json");
    let got: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 8);
    assert_eq!(entry("base:safe")["fields"]["slots"], SAFE_SLOTS);
    assert_eq!(entry("base:safe")["tier"], 2);
    assert_eq!(entry("base:lift_pad")["fields"]["max_span"], LIFT_MAX_SPAN);
    assert_eq!(entry("base:glider")["fields"]["fall_per_second"], 2);
    assert_eq!(entry("base:glider")["fields"]["forward_per_second"], 8);
    assert_eq!(entry("base:sponge")["fields"]["radius"], SPONGE_RADIUS);
    assert_eq!(
        entry("base:bounce_pad")["fields"]["bounce_height"],
        BOUNCE_RISE
    );
    assert_eq!(entry("base:heal_pad")["tier"], 3);
}

#[test]
fn safe_opens_for_owner_and_team_only_and_gates_automation() {
    assert_eq!(SAFE_SLOTS, 27);
    let mut s = Safe::new(1, vec![2, 3]);
    assert!(s.can_open(1) && s.can_open(2) && s.can_open(3));
    assert!(!s.can_open(9));
    assert!(
        !s.automation_may_insert() && !s.automation_may_extract(),
        "默认禁自动化"
    );
    assert!(!s.set_automation(2, Automation::InOnly), "成员不能改档");
    assert!(s.set_automation(1, Automation::InOnly));
    assert!(s.automation_may_insert() && !s.automation_may_extract());
    assert!(s.set_automation(1, Automation::OutOnly));
    assert!(!s.automation_may_insert() && s.automation_may_extract());
}

#[test]
fn desk_bell_sounds_and_pulses_for_given_ticks() {
    let mut b = DeskBell::default();
    assert!(!b.output(0));
    assert!(b.press(100, 5), "按下发声");
    assert!(b.output(100) && b.output(104));
    assert!(!b.output(105), "100 + 5 = 105 刻结束");
    assert!(b.press(105, 5), "脉冲结束后再按再次发声");
    assert!(!b.press(107, 5), "脉冲中再按只续不重发");
    assert!(b.output(111) && !b.output(112));
}

#[test]
fn fluid_gauge_reads_amount_percent_and_flow() {
    let g = read_gauge(250, 1000, 200);
    assert_eq!((g.amount, g.capacity, g.percent), (250, 1000, 25));
    assert_eq!(g.flow, Flow::In);
    assert_eq!(read_gauge(250, 1000, 300).flow, Flow::Out);
    assert_eq!(read_gauge(250, 1000, 250).flow, Flow::Still);
    assert_eq!(read_gauge(999, 1000, 0).percent, 99, "向下取整");
    assert_eq!(read_gauge(0, 0, 0).percent, 0);
}

#[test]
fn heal_pad_heals_with_power_and_stops_when_attacked() {
    let mut p = HealPad::default();
    assert_eq!(p.tick(true, 10, 50, 100, 2, 3), (52, 3));
    assert_eq!(p.tick(true, 2, 52, 100, 2, 3), (52, 0), "电量不够不恢复");
    assert_eq!(p.tick(true, 10, 99, 100, 2, 3), (100, 3), "不超过上限");
    assert_eq!(p.tick(true, 10, 100, 100, 2, 3), (100, 0), "满血不耗电");
    assert_eq!(p.tick(false, 10, 50, 100, 2, 3), (50, 0), "没站上不恢复");
    p.attacked();
    assert_eq!(p.tick(true, 10, 50, 100, 2, 3), (50, 0), "被攻击即中断");
    assert_eq!(p.tick(false, 10, 50, 100, 2, 3), (50, 0));
    assert_eq!(p.tick(true, 10, 50, 100, 2, 3), (52, 3), "离开再站上恢复");
}

#[test]
fn lift_pad_goes_to_nearest_pad_within_32() {
    let pads = [10, 30, 62, 63, 100];
    assert_eq!(lift_target(&pads, 10, Lift::Up), Some(30));
    assert_eq!(
        lift_target(&pads, 30, Lift::Up),
        Some(62),
        "相隔 32 刚好可达"
    );
    assert_eq!(lift_target(&pads, 62, Lift::Up), Some(63));
    assert_eq!(lift_target(&pads, 63, Lift::Up), None, "63 到 100 相隔 37");
    assert_eq!(lift_target(&pads, 100, Lift::Down), None);
    assert_eq!(lift_target(&pads, 63, Lift::Down), Some(62));
    assert_eq!(lift_target(&pads, 30, Lift::Down), Some(10));
    assert_eq!(lift_target(&[10, 43], 10, Lift::Up), None, "相隔 33");
    assert_eq!(lift_target(&[], 0, Lift::Up), None);
}

#[test]
fn glider_falls_2_and_flies_8_blocks_per_second() {
    assert!(glider_deployed(true, true));
    assert!(!glider_deployed(true, false) && !glider_deployed(false, true));
    // 20 刻每秒：20 刻 = 1 秒 → 水平 8 格、下落 2 格（毫格）。
    assert_eq!(glider_travel(20, 20), (8_000, 2_000));
    assert_eq!(glider_travel(60, 20), (24_000, 6_000));
    assert_eq!(glider_travel(1, 20), (400, 100));
    assert_eq!(glider_travel(0, 20), (0, 0));
}

#[test]
fn sponge_soaks_sources_within_radius_4_and_turns_wet_when_full() {
    let water = [
        (1, 0, 0),
        (4, 0, 0),
        (5, 0, 0),
        (3, 3, 0),
        (0, -2, 0),
        (0, 0, 4),
    ];
    // 半径 4（距离平方 ≤ 16）：(1,0,0)=1、(0,-2,0)=4、(4,0,0)=16、(0,0,4)=16 在内；
    // (5,0,0)=25 与 (3,3,0)=18 在外；同距 16 按 (y, x, z) 排，(0,0,4) 的 x 更小在前。
    let s = sponge_soak((0, 0, 0), &water, 10);
    assert_eq!(s.taken, vec![(1, 0, 0), (0, -2, 0), (0, 0, 4), (4, 0, 0)]);
    assert!(!s.wet, "没吸满");
    let full = sponge_soak((0, 0, 0), &water, 2);
    assert_eq!(full.taken, vec![(1, 0, 0), (0, -2, 0)]);
    assert!(full.wet, "吸满变湿海绵");
    assert!(!sponge_soak((0, 0, 0), &[], 3).wet);
    assert_eq!(entry("base:sponge")["fields"]["dries_in"], "furnace");
}

#[test]
fn bounce_pad_rises_6_without_fall_damage_unless_sneaking() {
    let b = bounce_land(false).unwrap();
    assert_eq!(b.rise, 6);
    assert!(b.fall_damage_free && b.keeps_horizontal_speed);
    assert_eq!(bounce_land(true), None, "潜行穿过");
}
