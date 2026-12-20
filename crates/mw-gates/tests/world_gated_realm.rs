//! 封印区内容组玩法验收：读分片，驱动 `world_gated_realm`。
//! 期望值按设计文档 gated-realm.md 的验收样例与 Issue 说明列手工推导，不取自被测实现。

use mw_gates::world_gated_realm::*;
use mw_gates::{Trial, TrialProgress, TrialState};
use std::collections::BTreeSet;
use std::path::Path;

fn shard_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    quoted(&body[..body.find(']').unwrap()])
        .into_iter()
        .collect()
}

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

fn read_shard() -> String {
    std::fs::read_to_string(shard_path("shards/world-gated-realm/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-gated-realm");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 44);
    assert!(Path::new(&shard_path("shards/world-gated-realm/README.md")).is_file());
}

fn steel() -> Trial {
    // 样例：任意连续 300 秒内交付 60 块钢板。
    Trial {
        window_ms: 300_000,
        need: 60,
    }
}

#[test]
fn altar_one_is_the_sample_trial_with_300s_window() {
    let t = trial_for_altar("base:trial_altar_1").unwrap();
    assert_eq!(t, steel());
    let text = read_shard();
    let e = entry_text(&text, "base:trial_altar_1");
    assert!(e.contains("\"need\": 60") && e.contains("\"window_secs\": 300"));
    assert!(e.contains("\"provisional\": true"));
    assert_eq!(trial_for_altar("base:trial_altar_0"), None);
    assert_eq!(trial_for_altar("base:trial_altar_7"), None);
    assert_eq!(trial_for_altar("base:offering_altar_1"), None);
    for n in 1..=6 {
        assert!(trial_for_altar(&format!("base:trial_altar_{n}")).is_some());
        assert_eq!(
            trial_for_altar(&format!("base:trial_altar_{n}"))
                .unwrap()
                .window_ms,
            300_000
        );
    }
}

#[test]
fn window_is_left_open_right_closed() {
    // t = 400 秒：窗口 (100, 400]。
    assert!(!in_window(400_000, 100_000, 300_000));
    assert!(in_window(400_000, 100_001, 300_000));
    assert!(in_window(400_000, 400_000, 300_000));
    assert!(!in_window(400_000, 400_001, 300_000));
    assert!(in_window(100_000, 0, 300_000));
}

#[test]
fn manual_and_logistics_deliveries_follow_the_design_table() {
    let t = steel();
    let mut s = TrialState::default();
    // 第 50、250、400、420 秒各 20 块：第 420 秒窗口 (120, 420] 内 60，当刻解封。
    let table = [
        (50, 20, 40, false),
        (250, 40, 20, false),
        (400, 40, 20, false),
        (420, 60, 0, true),
    ];
    for (sec, in_window, remaining, unlocked) in table {
        let p = s.deliver(&t, sec * 1000, 20);
        assert_eq!(
            p,
            TrialProgress {
                in_window,
                remaining,
                unlocked
            },
            "{sec}"
        );
    }
    assert_eq!(s.unlocked_at(), Some(420_000));
}

#[test]
fn second_sample_unlocks_at_150s() {
    let mut s = TrialState::default();
    for sec in [50, 100, 150, 500] {
        s.deliver(&steel(), sec * 1000, 20);
    }
    assert_eq!(s.unlocked_at(), Some(150_000));
}

#[test]
fn panel_shows_total_and_remaining() {
    let mut s = TrialState::default();
    let p = s.deliver(&steel(), 50_000, 20);
    assert_eq!(panel_text(&p, 60), "窗口内 20/60，还差 40");
    let p = s.deliver(&steel(), 250_000, 20);
    assert_eq!(panel_text(&p, 60), "窗口内 40/60，还差 20");
    let p = s.deliver(&steel(), 260_000, 20);
    assert_eq!(panel_text(&p, 60), "已解封");
}

#[test]
fn offering_exchanges_one_per_need_delivered() {
    assert_eq!(exchange_refined(59, 60), 0);
    assert_eq!(exchange_refined(60, 60), 1);
    assert_eq!(exchange_refined(119, 60), 1);
    assert_eq!(exchange_refined(180, 60), 3);
    assert_eq!(exchange_refined(5, 0), 0);
    let text = read_shard();
    for n in 1..=6 {
        let e = entry_text(&text, &format!("base:offering_altar_{n}"));
        assert!(e.contains("\"exchange_need_for_one\": 1") && e.contains("\"provisional\": true"));
    }
}

#[test]
fn beacon_lists_unsealed_zones_in_order() {
    let mut states: Vec<TrialState> = (0..6).map(|_| TrialState::default()).collect();
    assert!(unlocked_zones(&states).is_empty());
    states[2].deliver(&Trial::for_zone(3).unwrap(), 1000, 30);
    states[0].deliver(&steel(), 1000, 60);
    states[4].deliver(&Trial::for_zone(5).unwrap(), 1000, 11);
    assert_eq!(unlocked_zones(&states), [1, 3]);
    assert_eq!(unlocked_zones(&states[..2]), [1]);
}

#[test]
fn zone_ids_are_six_consistent_families_covered_by_the_shard() {
    let ids = shard_ids(&read_shard());
    let mut seen = BTreeSet::new();
    for zone in 1..=6u8 {
        let z = zone_ids_of(zone).unwrap();
        for id in [
            z.ore,
            z.ore_chunk,
            z.trial_altar,
            z.offering_altar,
            z.refined,
            z.material,
        ] {
            assert!(ids.contains(id), "{id}");
            assert!(id.ends_with(&format!("_{zone}")), "{id}");
            seen.insert(id);
        }
        assert_eq!(zone_from_id(z.trial_altar), Some(zone));
    }
    assert_eq!(seen.len(), 36);
    assert_eq!(zone_ids_of(0), None);
    assert_eq!(zone_ids_of(7), None);
}

#[test]
fn seal_aura_is_harmless_data_and_ores_are_sustainably_minable() {
    let text = read_shard();
    assert!(entry_text(&text, "base:realm_seal_aura").contains("\"damage\": 0"));
    assert!(entry_text(&text, "base:realm_seal_aura").contains("\"kind\": \"data\""));
    for n in 1..=6 {
        let e = entry_text(&text, &format!("base:ore_realm_{n}"));
        assert!(e.contains("\"root_drill_sustained\": true"));
        assert!(e.contains(&format!("\"specialty\": \"base:specialty_realm_{n}\"")));
    }
}
