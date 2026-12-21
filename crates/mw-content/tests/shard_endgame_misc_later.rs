//! 终局 · 零散条目（later）分片验收（#771）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use std::path::Path;

const GROUP: &str = "endgame-misc-later";

fn load() -> Shard {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/shards")
        .join(GROUP)
        .join("shard.json");
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(shard: &'a Shard, id: &str) -> &'a ShardEntry {
    shard.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = load();
    assert_eq!(shard.group, GROUP);
    let plan = shard_plan(GROUP).unwrap();
    assert_eq!(plan, vec!["base:fluid_flow_gate".to_owned()]);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

/// 说明列：串在管道上，按信号线性限定每秒流量；与能量流量闸同规则：信号 0 全关、15 全开；档位 t4；提议项。
#[test]
fn fluid_flow_gate_matches_the_description_column() {
    let shard = load();
    let e = entry(&shard, "base:fluid_flow_gate");
    assert_eq!(e.kind, "fluid");
    assert_eq!(e.tier, Some(4));
    assert!(e.provisional, "说明列写“提议”");
    let f = &e.fields;
    assert_eq!(f["class"], "fluid");
    assert_eq!(f["role"], "flow_gate");
    assert_eq!(f["medium"], "fluid_pipe");
    assert_eq!(f["placement"], "in_series_on_pipe");
    assert_eq!(f["limit"], "linear_by_signal");
    assert_eq!(
        (&f["signal_min"], &f["signal_max"]),
        (&0.into(), &15.into())
    );
    assert_eq!((&f["closed_at"], &f["open_at"]), (&0.into(), &15.into()));
    assert_eq!(f["rate_basis"], "per_second");
    assert_eq!(f["same_rule_as"], "base:vault_flow_gate");
    // 没给最大通过量，不编造。
    assert_eq!(f["max_per_s"], "pending");
    assert!(!f.contains_key("recipes"));
}
