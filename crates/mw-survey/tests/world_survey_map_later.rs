//! 勘测图后期内容组玩法验收：读分片，驱动 `world_survey_map_later`。期望值按 Issue 说明列手工推导。

use mw_survey::world_survey_map_later::*;
use mw_survey::{Entry, Layer, Reading, SiteKey, SiteKind};
use std::collections::BTreeSet;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn key(x: i64) -> SiteKey {
    SiteKey {
        kind: SiteKind::Deposit,
        pos: [x, 0, 0],
    }
}

#[test]
fn shard_ids_equal_plan() {
    let s =
        std::fs::read_to_string(shard_path("shards/world-survey-map-later/shard.json")).unwrap();
    let p = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    assert_eq!(ids(&s), plan(&p, "world-survey-map-later"));
    assert_eq!(ids(&s).len(), 11);
    assert!(s.contains("\"run_ms\": 600000"));
}

#[test]
fn probe_rod_reports_first_feature_within_three_cells() {
    use Probe::*;
    assert_eq!(probe_rod(&[Solid, Water, Ore]), Some((Water, 2)));
    assert_eq!(probe_rod(&[Solid, Solid, Void]), Some((Void, 3)));
    assert_eq!(probe_rod(&[Solid, Solid, Solid, Ore]), None);
    assert_eq!(probe_rod(&[Ore]), Some((Ore, 1)));
}

#[test]
fn waypoints_toggle_and_merge_without_touching_knowledge() {
    let layer = Layer::default();
    let mut a = Waypoints::default();
    assert!(a.toggle(key(1)));
    assert!(a.shown(&key(1)));
    assert!(!a.toggle(key(1)));
    assert!(a.is_empty());
    let mut b = Waypoints::default();
    b.toggle(key(2));
    a.toggle(key(1));
    a.merge(&b);
    assert_eq!(a.len(), 2);
    assert!(layer.get(&key(1)).is_none());
}

#[test]
fn filter_highlights_selected_and_dims_rest() {
    let mut f = Filter::default();
    assert_eq!(f.emphasis("iron"), Emphasis::Normal);
    f.toggle("iron");
    f.toggle("copper");
    assert_eq!(f.emphasis("iron"), Emphasis::Highlight);
    assert_eq!(f.emphasis("tin"), Emphasis::Dim);
    f.toggle("iron");
    assert_eq!(f.emphasis("iron"), Emphasis::Dim);
}

#[test]
fn depleted_mark_is_automatic_and_cancellable() {
    let mut layer = Layer::default();
    let k = key(5);
    layer.record(
        k,
        Entry {
            level: 3,
            reading: Some(Reading {
                remaining: 1,
                at_ms: 10,
            }),
        },
    );
    let mut m = DepletedMarks::default();
    assert!(!m.marked(&layer, &k));
    layer.on_mined(k, 20);
    assert!(m.marked(&layer, &k));
    m.cancel(k);
    assert!(!m.marked(&layer, &k));
    // 读数回升后取消记录失效，再次采空重新标记。
    layer.record(
        k,
        Entry {
            level: 3,
            reading: Some(Reading {
                remaining: 4,
                at_ms: 30,
            }),
        },
    );
    m.refresh(&layer);
    layer.on_mined(k, 40);
    layer.on_mined(k, 41);
    layer.on_mined(k, 42);
    layer.on_mined(k, 43);
    assert!(m.marked(&layer, &k));
}

#[test]
fn layer_reset_needs_confirm_and_keeps_team_layer() {
    let mut mine = Layer::default();
    mine.discover(key(1));
    mine.discover(key(2));
    let mut team = Layer::default();
    team.discover(key(9));
    assert_eq!(
        reset_layer(&mut mine, &team, false),
        ResetOutcome::NeedsConfirm
    );
    assert_eq!(mine.count_at_least(SiteKind::Deposit, 1), 2);
    assert_eq!(
        reset_layer(&mut mine, &team, true),
        ResetOutcome::Cleared {
            removed: 2,
            team_kept: 1
        }
    );
    assert_eq!(mine.count_at_least(SiteKind::Deposit, 0), 0);
    assert_eq!(team.count_at_least(SiteKind::Deposit, 1), 1);
}

#[test]
fn drill_trophy_needs_ten_uninterrupted_minutes() {
    let mut d = DrillRun::default();
    assert!(!d.observe(true, 0));
    assert!(!d.observe(true, 599_999));
    assert!(d.observe(true, 600_000));
    let mut d = DrillRun::default();
    d.observe(true, 0);
    d.observe(false, 300_000);
    assert!(!d.observe(true, 600_000));
    assert!(!d.observe(true, 1_199_999));
    assert!(d.observe(true, 1_200_000));
}

#[test]
fn outcrop_tiers_are_one_to_four() {
    assert_eq!(outcrop_tier("base:outcrop_titanium"), Some(1));
    assert_eq!(outcrop_tier("base:outcrop_reef_slag"), Some(4));
    assert_eq!(outcrop_tier("base:nope"), None);
}
