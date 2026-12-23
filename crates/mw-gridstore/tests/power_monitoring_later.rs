//! 电力监控后期内容玩法验收：读分片，驱动 `power_monitoring_later`。
//! 期望值取自 Issue 说明列（24 小时、只读等）并手工推导，不取自被测实现。
//! 本包不引入 JSON 依赖：分片条目标识都写成 `"id": "..."`。

use mw_coord::coord;
use mw_gridstore::power_monitoring_later::*;
use mw_gridstore::Window;
use std::collections::BTreeSet;

const GROUP: &str = "power-power-monitoring-later";
const HOUR: u64 = 3_600_000;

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

fn ev(at_ms: u64, x: i32, reason: OutageReason) -> OutageEvent {
    OutageEvent {
        at_ms,
        pos: [coord(x), 64, -3],
        reason,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    assert_eq!(shard_ids(), plan_ids());
    assert_eq!(shard_ids().len(), 12);
    let t = shard_text();
    assert!(t.contains("\"record_span_hours\": 24"));
    assert!(t.contains("\"read_only\": true"));
    assert!(!t.contains("provisional"));
}

#[test]
fn recorder_keeps_only_the_last_24_hours() {
    assert_eq!(RECORD_SPAN_MS, 24 * HOUR);
    let mut r = OutageRecorder::new();
    r.record(ev(0, 1, OutageReason::Paused));
    r.record(ev(10 * HOUR, 2, OutageReason::Blackout));
    r.record(ev(23 * HOUR, 3, OutageReason::Paused));
    // 第 24 小时整：第 0 秒的记录刚好满 24 小时，过期；其余仍在。
    let v = r.view(24 * HOUR);
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].pos[0], 3); // 最新在前
    assert_eq!(v[1].pos[0], 2);
    // 第 24 小时少 1 毫秒时三条都在。
    assert_eq!(r.view(24 * HOUR - 1).len(), 3);
    // 到第 34 小时第 10 小时那条也过期。
    assert_eq!(r.view(34 * HOUR).len(), 1);
}

#[test]
fn recorder_prunes_on_record_and_locates_click() {
    let mut r = OutageRecorder::new();
    r.record(ev(0, 1, OutageReason::Paused));
    r.record(ev(30 * HOUR, 9, OutageReason::Blackout));
    // 记第二条时，第一条已满 30 小时，被丢弃。
    assert_eq!(r.view(30 * HOUR).len(), 1);
    assert_eq!(r.locate(30 * HOUR, 0), Some([9, 64, -3]));
    assert_eq!(r.locate(30 * HOUR, 1), None);
    r.prune(60 * HOUR);
    assert!(r.view(60 * HOUR).is_empty());
}

#[test]
fn grid_meter_records_without_changing_power() {
    let mut m = GridMeter::new();
    // 40 单位/秒持续 10 秒：累计 400 单位，平均 40,000 毫单位/秒。
    for _ in 0..10 {
        assert_eq!(m.pass(1_000, 40), 40);
    }
    let r = m.reading(Window::S10);
    assert_eq!(r.last_power, 40);
    assert_eq!(r.total_units, 400);
    assert_eq!(r.average_milli, 40_000);
}

#[test]
fn lamp_shows_reason_horn_only_sounds() {
    let mut lamp = Alarm::new(AlarmKind::Lamp);
    let mut horn = Alarm::new(AlarmKind::Horn);
    assert!(!lamp.lit() && !horn.sounding());
    lamp.update(true, Some("电源出力不足"));
    horn.update(true, Some("电源出力不足"));
    assert!(lamp.lit() && !lamp.sounding());
    assert!(horn.sounding() && !horn.lit());
    assert_eq!(lamp.shown_reason(), Some("电源出力不足"));
    assert_eq!(horn.shown_reason(), None);
    lamp.update(false, None);
    assert!(!lamp.lit());
    assert_eq!(lamp.shown_reason(), None);
    assert!(signal_carry(true) && !signal_carry(false));
}

#[test]
fn config_card_copies_present_fields_only() {
    let source = DeviceConfig {
        threshold: Some((80, 20)),
        priority: Some(2),
        layout: None,
    };
    let mut card = ConfigCard::default();
    card.copy_from(&source);
    let mut target = DeviceConfig {
        threshold: Some((10, 5)),
        priority: None,
        layout: Some(vec![7, 8]),
    };
    card.paste_to(&mut target);
    assert_eq!(target.threshold, Some((80, 20)));
    assert_eq!(target.priority, Some(2));
    assert_eq!(target.layout, Some(vec![7, 8])); // 卡里没有布局，保持原值
}

#[test]
fn handheld_screen_is_read_only_and_follows_layout() {
    let s = HandheldScreen::bind(&[3, 1, 9]);
    let readings = [(1, 500), (2, 700), (3, -4)];
    // 按布局顺序 3、1，9 无读数跳过。
    assert_eq!(s.view(&readings), vec![(3, -4), (1, 500)]);
    assert_eq!(s.operate(), Err(ScreenError::ReadOnly));
}

#[test]
fn occupancy_permille_rounds_down() {
    assert_eq!(occupancy_permille(30, 60), 500);
    assert_eq!(occupancy_permille(1, 3), 333);
    assert_eq!(occupancy_permille(90, 60), 1500); // 过载
    assert_eq!(occupancy_permille(5, 0), 0);
}
