//! 浮礁带内容组玩法验收：读分片，驱动 `world_frontier_islands`。
//! 期望值按设计文档 frontier-islands.md 的验收样例手工推导，不取自被测实现。

use mw_ruins::world_frontier_islands::*;
use mw_ruins::{island_in_cell, IslandConfig, SeededRolls, Theme};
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
    std::fs::read_to_string(shard_path("shards/world-frontier-islands/shard.json")).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&read_shard());
    let plan_text = std::fs::read_to_string(shard_path("shard-plan.json")).unwrap();
    let plan = plan_ids(&plan_text, "world-frontier-islands");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 22);
    assert!(Path::new(&shard_path("shards/world-frontier-islands/README.md")).is_file());
}

// 样例：C = 1,000、r = 2，第 0 秒满储能。
fn sample() -> Cluster {
    Cluster::full(1000, 2)
}

#[test]
fn tap_p6_drains_four_per_second_and_empties_at_250() {
    let mut c = sample();
    assert_eq!(c.advance(6, 249), 6 * 249);
    assert_eq!(c.stored, 1000 - 4 * 249);
    assert_eq!(c.step(6), 6);
    assert_eq!(c.stored, 0);
    // 第 250 秒之后输出降为 r = 2。
    assert_eq!(c.step(6), 2);
    assert_eq!(c.stored, 0);
}

#[test]
fn output_total_to_400s_is_1800_then_refill_to_900s() {
    let mut c = sample();
    assert_eq!(c.advance(6, 400), 6 * 250 + 2 * 150);
    assert_eq!(c.stored, 0);
    // 第 400 秒把 p 改为 0，每秒恢复 2，第 900 秒回满。
    assert_eq!(c.advance(0, 499), 0);
    assert_eq!(c.stored, 998);
    assert_eq!(c.advance(0, 1), 0);
    assert_eq!(c.stored, 1000);
    // 回满后封顶，不超过容量。
    c.advance(0, 50);
    assert_eq!(c.stored, 1000);
}

#[test]
fn p_equal_r_runs_forever_and_p_below_r_stays_full() {
    let mut c = sample();
    assert!(c.sustainable(2));
    assert!(!c.sustainable(3));
    assert_eq!(c.advance(2, 100_000), 200_000);
    assert_eq!(c.stored, 1000);
    assert_eq!(c.secs_until_floor(2), None);
    assert_eq!(c.secs_until_floor(1), None);
}

#[test]
fn partial_second_uses_remaining_stock_plus_recovery() {
    // 储能 3、r = 2：可用 5，p = 6 时本秒输出 5，储能清零。
    let mut c = Cluster {
        capacity: 1000,
        recover: 2,
        stored: 3,
    };
    assert_eq!(c.step(6), 5);
    assert_eq!(c.stored, 0);
}

#[test]
fn gauge_estimates_match_the_sample() {
    let mut c = sample();
    assert_eq!(c.secs_until_floor(6), Some(250));
    assert_eq!(c.secs_to_full(), Some(0));
    c.advance(6, 100);
    // 储能 600，净减 4，还要 150 秒。
    assert_eq!(c.secs_until_floor(6), Some(150));
    // 向上取整：储能 601 时净减 4 要 151 秒。
    c.stored = 601;
    assert_eq!(c.secs_until_floor(6), Some(151));
    // 缺 399，r = 2，向上取整 200 秒。
    assert_eq!(c.secs_to_full(), Some(200));
    c.recover = 0;
    assert_eq!(c.secs_to_full(), None);
}

#[test]
fn stepping_in_pieces_equals_one_advance() {
    let (mut a, mut b) = (sample(), sample());
    let out_a = a.advance(6, 333);
    let out_b: u64 = (0..37).map(|_| b.advance(6, 9)).sum();
    assert_eq!(out_a, out_b);
    assert_eq!(a, b);
}

#[test]
fn themes_map_to_cluster_and_ore_ids_in_the_shard() {
    let text = read_shard();
    let ids = shard_ids(&text);
    for t in [Theme::Crystal, Theme::Slag, Theme::Tundra] {
        assert!(ids.contains(cluster_id(t)), "{t:?}");
    }
    assert_eq!(reef_ore_id(Theme::Crystal), Some("base:ore_reef_crystal"));
    assert_eq!(reef_ore_id(Theme::Slag), Some("base:ore_reef_slag"));
    assert_eq!(reef_ore_id(Theme::Tundra), None);
    assert!(ids.contains("base:ore_reef_crystal") && ids.contains("base:ore_reef_slag"));
}

#[test]
fn island_plan_gives_cluster_site_with_its_theme_id() {
    let cfg = IslandConfig::default();
    let r = SeededRolls { seed: 11 };
    let mut seen = BTreeSet::new();
    for cx in -20..20 {
        for cz in -20..20 {
            if let Some(p) = island_in_cell(&cfg, &r, cx, cz) {
                let (pos, id) = cluster_site(&p);
                assert_eq!(pos, p.cluster);
                assert!(id.starts_with("base:energy_cluster_"));
                seen.insert(id);
            }
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
}

#[test]
fn shard_data_matches_description() {
    let t = read_shard();
    for id in ["crystal", "slag", "tundra"] {
        let e = entry_text(&t, &format!("base:energy_cluster_{id}"));
        assert!(e.contains("\"provisional\": true"), "{id}");
        assert!(
            e.contains("\"sample_capacity\": 1000") && e.contains("\"sample_recover_per_s\": 2")
        );
    }
    for (tier, id) in [(4, "t4"), (5, "t5"), (6, "t6")] {
        let e = entry_text(&t, &format!("base:energy_cluster_tap_{id}"));
        assert!(e.contains(&format!("\"tier\": {tier}")));
    }
    assert!(entry_text(&t, "base:reef_hopper").contains("\"fall_damage\": false"));
}
