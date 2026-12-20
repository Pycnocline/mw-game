//! 世界与采掘 · 各区域矿床表分片验收（#763）：id 与预期清单相等，逐字段核对说明列。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use std::path::Path;

const GROUP: &str = "world-region-ore-tables";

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
    assert_eq!(plan.len(), 23);
    let c = coverage(&shard, &plan);
    assert!(c.missing.is_empty(), "缺少 {:?}", c.missing);
    assert!(c.extra.is_empty(), "多余 {:?}", c.extra);
}

#[test]
fn outer_roots_split_two_two_two_one() {
    let shard = load();
    let region_of = |n: u32| {
        let e = entry(&shard, &format!("base:ore_root_{n}"));
        assert_eq!(e.kind, "block");
        assert_eq!(e.tier, Some(1));
        assert_eq!(
            e.fields["desc"],
            "补：近外域 2、远外域 2、深外域 2、浮礁 1 的矿根，各区域矿床表引用。"
        );
        assert_eq!(e.fields["root_index"], n);
        e.fields["region"].as_str().unwrap().to_owned()
    };
    let regions: Vec<String> = (5..=11).map(region_of).collect();
    let count = |r: &str| regions.iter().filter(|x| *x == r).count();
    assert_eq!(count("near"), 2);
    assert_eq!(count("far"), 2);
    assert_eq!(count("deep"), 2);
    assert_eq!(count("reef"), 1);
    let reef = entry(&shard, "base:ore_root_11");
    assert_eq!(reef.fields["reserved"], true);
    assert_eq!(reef.fields["kinds"].as_array().unwrap().len(), 0);
    let r5 = entry(&shard, "base:ore_root_5");
    assert_eq!(r5.fields["kinds"][0], "near_titanium");
}

#[test]
fn root_kinds_match_region_tables() {
    // 与区域矿床表（只读 JSON）互相核对：矿床引用的矿根序号与分片一致。
    let shard = load();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mw-oredist/data/regions");
    for region in ["near", "far", "deep"] {
        let text = std::fs::read_to_string(dir.join(format!("{region}.json"))).unwrap();
        let table: serde_json::Value = serde_json::from_str(&text).unwrap();
        for kind in table["kinds"].as_array().unwrap() {
            let root = kind["root"].as_u64().unwrap();
            let e = entry(&shard, &format!("base:ore_root_{root}"));
            assert_eq!(e.fields["region"], region);
            let listed = e.fields["kinds"].as_array().unwrap();
            assert!(listed.contains(&kind["id"]), "{root} 缺 {}", kind["id"]);
        }
    }
}

#[test]
fn iridium_fields() {
    let shard = load();
    let e = entry(&shard, "base:ore_iridium");
    assert_eq!(e.kind, "block");
    assert_eq!(e.tier, Some(3));
    assert_eq!(e.fields["desc"], "深外域特产金属矿，能级 6、7 设备的原料。");
    assert_eq!(e.fields["specialty_region"], "deep");
    assert_eq!(
        e.fields["required_energy_levels"],
        serde_json::json!([6, 7])
    );
    assert_eq!(e.fields["root"], "base:ore_root_10");
    assert_eq!(
        entry(&shard, "base:mat_iridium").fields["source_ore"],
        "base:ore_iridium"
    );
}

#[test]
fn scatter_home_is_fixed_not_random() {
    let shard = load();
    let e = entry(&shard, "base:ore_scatter_home");
    assert_eq!(e.tier, Some(0));
    assert_eq!(
        e.fields["desc"],
        "每柱每深度带固定数量，开采得 1 块该区域痕量矿，不随机。"
    );
    assert_eq!(e.fields["yield_per_mine"], 1);
    assert_eq!(e.fields["random"], false);
    assert_eq!(e.fields["column"], serde_json::json!([16, 16]));
    assert_eq!(e.fields["trace_ore"], "base:ore_zinc");
    assert_eq!(
        e.fields["counts"],
        serde_json::json!({"shallow": 2, "mid": 4, "deep": 6})
    );
    assert!(e.provisional);
    // 碎石带区域表没有零散矿点，不编造点数。
    let belt = entry(&shard, "base:ore_scatter_belt");
    assert_eq!(belt.fields["yield_per_mine"], 1);
    assert!(!belt.fields.contains_key("counts"));
    assert!(!belt.fields.contains_key("trace_ore"));
}

#[test]
fn clumps_chunks_and_silver() {
    let shard = load();
    for k in ["a", "b", "c", "d"] {
        let e = entry(&shard, &format!("base:ore_clump_{k}"));
        assert_eq!(e.tier, Some(3));
        assert_eq!(e.fields["has_root"], false);
        assert_eq!(e.fields["clump_type"], k.to_uppercase());
    }
    assert_eq!(
        entry(&shard, "base:ore_clump_d").fields["main_ore"],
        "base:ore_titanium"
    );
    for (m, region) in [
        ("titanium", "near"),
        ("tungsten", "far"),
        ("iridium", "deep"),
    ] {
        let e = entry(&shard, &format!("base:item_ore_chunk_{m}"));
        assert_eq!(e.tier, Some(1));
        assert_eq!(e.fields["from_ore"], format!("base:ore_{m}"));
        assert_eq!(e.fields["specialty_region"], region);
    }
    let silver = entry(&shard, "base:ore_silver");
    assert_eq!(silver.tier, Some(2));
    assert_eq!(silver.fields["yields"], "base:mat_silver");
    assert_eq!(
        entry(&shard, "base:mat_silver").fields["source_ore"],
        "base:ore_silver"
    );
}
