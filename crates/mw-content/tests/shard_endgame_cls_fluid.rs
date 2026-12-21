//! 终局 · 流体分片验收（#635）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::json;
use std::path::Path;

const GROUP: &str = "endgame-cls-fluid";

fn load() -> Shard {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/shards")
        .join(GROUP)
        .join("shard.json");
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(shard: &'a Shard, id: &str) -> &'a ShardEntry {
    shard
        .entries
        .iter()
        .find(|e| e.id == format!("base:{id}"))
        .unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = load();
    assert_eq!(shard.group, GROUP);
    let plan = shard_plan(GROUP).unwrap();
    assert_eq!(plan.len(), 16);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
    for e in &shard.entries {
        assert_eq!(e.kind, "fluid", "{}", e.id);
        assert!(!e.provisional, "{}", e.id);
    }
}

/// 说明列：催化液每批消耗常规 1,000、汇聚 600 毫升；残液每批产出常规 900、汇聚 570，可再生。
#[test]
fn catalyst_fluid_and_residue_volumes_per_tier() {
    let shard = load();
    for t in 4..=7u8 {
        let f = entry(&shard, &format!("catalyst_fluid_t{t}"));
        assert_eq!(f.tier, Some(t));
        assert_eq!(f.fields["unit"], json!("ml"));
        assert_eq!(
            f.fields["batch_cost_ml"],
            json!({"normal": 1000, "converge": 600})
        );
        let r = entry(&shard, &format!("catalyst_residue_t{t}"));
        assert_eq!(r.tier, Some(t));
        assert_eq!(
            r.fields["batch_output_ml"],
            json!({"normal": 900, "converge": 570})
        );
        assert_eq!(r.fields["regenerable"], json!(true));
        // 残液再生回同档催化液，催化液记着它从哪档残液来。
        assert_eq!(
            r.fields["regenerates_to"],
            json!(format!("base:catalyst_fluid_t{t}"))
        );
        assert_eq!(
            f.fields["regenerated_from"],
            json!(format!("base:catalyst_residue_t{t}"))
        );
    }
}

/// 每批净损耗：常规 1,000 − 900 = 100，汇聚 600 − 570 = 30（循环 L25、L27）。
#[test]
fn net_loss_per_batch_follows_from_the_columns() {
    let shard = load();
    let f = entry(&shard, "catalyst_fluid_t5");
    let r = entry(&shard, "catalyst_residue_t5");
    for (mode, loss) in [("normal", 100), ("converge", 30)] {
        let cost = f.fields["batch_cost_ml"][mode].as_i64().unwrap();
        let back = r.fields["batch_output_ml"][mode].as_i64().unwrap();
        assert_eq!(cost - back, loss, "{mode}");
    }
}

#[test]
fn resolver_medium_volumes() {
    let shard = load();
    let gas = entry(&shard, "resolver_medium_gas");
    assert_eq!(gas.tier, Some(5));
    assert_eq!(gas.fields["unit"], json!("l"));
    assert_eq!(gas.fields["batch_l"], json!(20_000));
    let hot = entry(&shard, "resolver_medium_hot");
    assert_eq!(hot.tier, Some(5));
    assert_eq!(hot.fields["batch_return_l"], json!(16_000));
    // 差额 4,000 升单列为工质损耗。
    assert_eq!(hot.fields["loss_l_per_batch"], json!(4_000));
    assert_eq!(hot.fields["uses"], json!(["generate_power", "cool_to_gas"]));
    assert_eq!(hot.fields["cools_to"], json!("base:resolver_medium_gas"));
}

#[test]
fn molten_alloys_hold_120_ml_per_unit_at_the_register_tiers() {
    let shard = load();
    for (n, t) in [("stellar", 7), ("catalyst", 6), ("primal", 7)] {
        let m = entry(&shard, &format!("{n}_alloy_molten"));
        assert_eq!(m.tier, Some(t));
        assert_eq!(m.fields["ml_per_unit"], json!(120));
        assert_eq!(m.fields["form"], json!("molten"));
    }
}

#[test]
fn plasma_stream_and_condensate_round_trip() {
    let shard = load();
    let s = entry(&shard, "plasma_stream");
    let c = entry(&shard, "plasma_condensate");
    assert_eq!((s.tier, c.tier), (Some(7), Some(7)));
    assert_eq!(s.fields["made_by"], json!("base:star_forge_plasma_bay"));
    assert_eq!(s.fields["condenses_to"], json!("base:plasma_condensate"));
    assert_eq!(c.fields["made_from"], json!("base:plasma_stream"));
    assert_eq!(c.fields["transportable"], json!(true));
    assert_eq!(c.fields["vaporizes_to"], json!("base:plasma_stream"));
    assert_eq!(c.fields["mix_with_stream_in_tank"], json!(false));
}

#[test]
fn residue_tank_blocks_new_batches_when_full() {
    let shard = load();
    let t = entry(&shard, "catalyst_residue_tank");
    assert_eq!(t.tier, Some(5));
    assert_eq!(t.fields["blocks_new_batch_when_no_space"], json!(true));
    assert_eq!(t.fields["capacity_ml"], json!("pending"));
    for tier in 4..=7 {
        assert_eq!(
            entry(&shard, &format!("catalyst_residue_t{tier}")).fields["stored_in"],
            json!("base:catalyst_residue_tank")
        );
    }
}
