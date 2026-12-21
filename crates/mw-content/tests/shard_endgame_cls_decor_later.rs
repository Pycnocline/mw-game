//! 终局 · 装饰（later）分片验收（#633）：id 与预期清单相等，并逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use serde_json::json;
use std::path::Path;

const GROUP: &str = "endgame-cls-decor-later";

fn load() -> Shard {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/shards")
        .join(GROUP)
        .join("shard.json");
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(shard: &'a Shard, name: &str) -> &'a ShardEntry {
    let id = format!("base:deco_{name}");
    shard.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = load();
    assert_eq!(shard.group, GROUP);
    let plan = shard_plan(GROUP).unwrap();
    assert_eq!(plan.len(), 32);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

/// 说明列与终局内容清单第 10 节通则：装饰块不参与结构成形，也不能替代外壳。
#[test]
fn every_decor_block_stays_out_of_structures() {
    let shard = load();
    for e in &shard.entries {
        assert_eq!(e.kind, "block", "{}", e.id);
        assert!(!e.provisional, "{}", e.id);
        assert_eq!(e.tier, None, "{}", e.id);
        assert_eq!(e.fields["class"], json!("decor"), "{}", e.id);
        assert_eq!(e.fields["structural"], json!(false), "{}", e.id);
        assert_eq!(e.fields["replaces_shell"], json!(false), "{}", e.id);
    }
}

#[test]
fn display_pieces_hold_nothing_and_burn_nothing() {
    let shard = load();
    // “不耗燃料、不产热”“不存流体”“不存能量”“不传热”。
    let sun = entry(&shard, "star_forge_sun_model");
    assert_eq!(sun.fields["burns_fuel"], json!(false));
    assert_eq!(sun.fields["produces_heat"], json!(false));
    assert_eq!(sun.fields["glow"], json!(true));
    assert_eq!(
        entry(&shard, "catalyst_display_tank").fields["stores_fluid"],
        json!(false)
    );
    assert_eq!(
        entry(&shard, "catalyst_display_tank").fields["transparent"],
        json!(true)
    );
    assert_eq!(
        entry(&shard, "vault_core_model").fields["stores_energy"],
        json!(false)
    );
    let phonon = entry(&shard, "star_forge_phonon_conduit");
    assert_eq!(phonon.fields["conducts_heat"], json!(false));
    assert_eq!(phonon.fields["glow"], json!(true));
}

#[test]
fn light_and_transparency_follow_register_text() {
    let shard = load();
    assert_eq!(entry(&shard, "star_lamp").fields["light"], json!("high"));
    assert_eq!(
        entry(&shard, "star_lamp").fields["light_level"],
        json!("pending")
    );
    assert_eq!(
        entry(&shard, "void_glass_block").fields["transparent"],
        json!(true)
    );
    assert_eq!(
        entry(&shard, "catalyst_glow_conduit").fields["glow"],
        json!(true)
    );
    assert_eq!(
        entry(&shard, "resolver_ring_lamp").fields["brightness_follows_batch_progress"],
        json!(true)
    );
}

#[test]
fn alloy_blocks_and_pillar_press_nine_ingots() {
    let shard = load();
    for alloy in ["primal", "stellar", "catalyst"] {
        let b = entry(&shard, &format!("{alloy}_alloy_block"));
        let r = &b.fields["recipes"][0];
        assert_eq!(
            r["inputs"],
            json!([[format!("base:{alloy}_alloy_ingot"), 9]])
        );
        assert_eq!(
            r["outputs"],
            json!([[format!("base:deco_{alloy}_alloy_block"), 1]])
        );
        // 可拆回九锭，兼作储物与建筑块。
        assert_eq!(
            b.fields["unpack"]["outputs"],
            json!([[format!("base:{alloy}_alloy_ingot"), 9]])
        );
        assert_eq!(b.fields["storage"], json!(true));
        assert_eq!(b.fields["building"], json!(true));
    }
    let p = entry(&shard, "primal_alloy_pillar");
    assert_eq!(
        p.fields["recipes"][0]["inputs"],
        json!([["base:primal_alloy_ingot", 9]])
    );
    assert_eq!(p.fields["load_bearing_look"], json!(true));
    // 说明列只写“压成”，没有写拆回：不编造。
    assert!(!p.fields.contains_key("unpack"));
}

#[test]
fn ceramic_variants_point_at_existing_base_pieces() {
    let shard = load();
    let ids: Vec<&str> = shard.entries.iter().map(|e| e.id.as_str()).collect();
    for name in [
        "star_ceramic_cracked",
        "star_ceramic_chiseled",
        "star_ceramic_overgrown",
    ] {
        let base = entry(&shard, name).fields["variant_of"].as_str().unwrap();
        assert!(ids.contains(&base), "{name} -> {base}");
    }
    assert_eq!(
        entry(&shard, "star_ceramic_cracked").fields["look"],
        json!("worn")
    );
    assert_eq!(
        entry(&shard, "star_ceramic_chiseled").fields["use"],
        json!(["capital", "wall_band"])
    );
    assert_eq!(
        entry(&shard, "star_ceramic_overgrown").fields["style"],
        json!("ruin")
    );
}

#[test]
fn display_blocks_show_what_the_register_says() {
    let shard = load();
    assert_eq!(
        entry(&shard, "dense_core_pedestal").fields["holds_dense_cores"],
        json!(1)
    );
    assert_eq!(
        entry(&shard, "dense_atlas_wall").fields["shows"],
        json!(["dense_cores_by_family", "family_stamps"])
    );
    assert_eq!(
        entry(&shard, "medal_case").fields["shows"],
        json!(["endgame_medals", "family_stamps"])
    );
    assert_eq!(
        entry(&shard, "star_ceramic_pillar").fields["load_bearing_look"],
        json!(true)
    );
    assert_eq!(
        entry(&shard, "resolver_pillar").fields["load_bearing_look"],
        json!(true)
    );
}
