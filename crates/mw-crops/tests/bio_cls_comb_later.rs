//! 后期蜂巢玩法验收：读分片，驱动 `bio_cls_comb_later` 公开接口。
//! 期望值取自登记册说明列，手工推导。

use mw_crops::bio_cls_comb_later::*;
use mw_genome::{Accum, Climate};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-cls-comb-later/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

fn spin(id: &str, n: u32) -> Vec<(&'static str, u32)> {
    species(id).unwrap().centrifuge(n)
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-cls-comb-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 17);
    let table: BTreeSet<String> = COMB_TABLE.iter().map(|s| s.id.to_owned()).collect();
    assert_eq!(table, want);
}

#[test]
fn frost_is_wild_recessive_cold_normal() {
    let s = species("base:comb_frost").unwrap();
    assert!(s.is_wild());
    assert_eq!(s.dominance, Dominance::Recessive);
    assert_eq!(s.center, Climate { temp: 0, humid: 1 });
    assert_eq!(s.comb_milli, 300);
    // 离心得 冰屑 2、蜂蜡 1/4；两个蜂巢翻倍。
    assert_eq!(
        spin("base:comb_frost", 1),
        [("base:ice_shard", 8), ("base:beeswax", 1)]
    );
    assert_eq!(
        spin("base:comb_frost", 2),
        [("base:ice_shard", 16), ("base:beeswax", 2)]
    );
    let e = entry("base:comb_frost");
    assert_eq!(e["fields"]["origin"]["kind"], "wild");
    assert_eq!(e["fields"]["recipes"][0]["outputs"][0][1], 8);
}

#[test]
fn marsh_is_wild_dominant_warm_wet() {
    let s = species("base:comb_marsh").unwrap();
    assert!(s.is_wild());
    assert_eq!(s.dominance, Dominance::Dominant);
    assert_eq!(s.center, Climate { temp: 2, humid: 2 });
    assert_eq!(
        spin("base:comb_marsh", 1),
        [("base:peat", 2), ("base:beeswax", 1)]
    );
    // 野外蜂巢不出现在任何突变候选里。
    let site = Site {
        humid: 2,
        ..Site::default()
    };
    assert!(candidates("base:comb_marsh", "base:comb_frost", &site).is_empty());
}

#[test]
fn deep_has_propolis_and_accumulates_per_cycle() {
    let s = species("base:comb_deep").unwrap();
    assert_eq!((s.comb_milli, s.propolis_milli), (250, 80));
    assert_eq!(s.center, Climate { temp: 1, humid: 1 });
    assert_eq!(s.dominance, Dominance::Recessive);
    assert_eq!(
        spin("base:comb_deep", 1),
        [("base:produce_shroom", 4), ("base:propolis", 1)]
    );
    // 250 千分件每周期：4 个周期整 1 件蜂巢；80 千分件：25 个周期 2 件蜂胶。
    let (mut comb, mut prop) = (Accum::default(), Accum::default());
    assert_eq!(comb.add(s.comb_milli, 100, 4), 1);
    assert_eq!(prop.add(s.propolis_milli, 100, 25), 2);
}

#[test]
fn shard_matches_table_for_every_species() {
    for s in &COMB_TABLE {
        let f = &entry(s.id)["fields"];
        assert_eq!(f["comb_milli"], s.comb_milli, "{}", s.id);
        assert_eq!(
            f["propolis_milli"].as_u64().unwrap_or(0),
            u64::from(s.propolis_milli)
        );
        assert_eq!(f["center"]["temp"], s.center.temp, "{}", s.id);
        assert_eq!(f["center"]["humid"], s.center.humid, "{}", s.id);
        let dom = if s.dominance == Dominance::Dominant {
            "dominant"
        } else {
            "recessive"
        };
        assert_eq!(f["dominance"], dom, "{}", s.id);
        match s.origin {
            Origin::Wild(_) => assert_eq!(f["origin"]["kind"], "wild"),
            Origin::Mutation { a, b, chance_bp } => {
                assert_eq!(
                    f["origin"]["parents"],
                    serde_json::json!([a, b]),
                    "{}",
                    s.id
                );
                assert_eq!(f["origin"]["chance_bp"], chance_bp, "{}", s.id);
            }
        }
        let out: Vec<(String, u64)> = f["recipes"][0]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| (o[0].as_str().unwrap().to_owned(), o[1].as_u64().unwrap()))
            .collect();
        let want: Vec<(String, u64)> = s
            .spin
            .iter()
            .map(|&(i, q)| (i.to_owned(), u64::from(q)))
            .collect();
        assert_eq!(out, want, "{}", s.id);
    }
}

#[test]
fn sugar_needs_normal_humidity_and_nectar_parent() {
    let dry = Site {
        humid: 0,
        ..Site::default()
    };
    let normal = Site {
        humid: 1,
        ..Site::default()
    };
    assert!(candidates("原野", "花蜜", &dry).is_empty());
    let got = candidates("花蜜", "原野", &normal);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].id, "base:comb_sugar");
    assert!(matches!(
        got[0].origin,
        Origin::Mutation {
            chance_bp: 1200,
            ..
        }
    ));
    assert_eq!(
        spin("base:comb_sugar", 1),
        [("base:sugar", 4), ("base:beeswax", 1)]
    );
}

#[test]
fn nearby_block_conditions_gate_fruit_and_compost() {
    let none = Site {
        humid: 1,
        ..Site::default()
    };
    assert!(candidates("base:comb_sugar", "林荫", &none).is_empty());
    let leaves = ["base:leaves_fruit"];
    let near = Site {
        humid: 1,
        nearby: &leaves,
        ethanol_quarters: 0,
    };
    let got = candidates("林荫", "base:comb_sugar", &near);
    assert_eq!(
        got.iter().map(|s| s.id).collect::<Vec<_>>(),
        ["base:comb_fruit"]
    );
}

#[test]
fn dye_combos_are_judged_in_table_order() {
    let flowers = ["base:flower_blue", "base:flower_red"];
    let site = Site {
        humid: 1,
        nearby: &flowers,
        ethanol_quarters: 0,
    };
    let got: Vec<_> = candidates("base:comb_seed", "base:comb_fruit", &site)
        .iter()
        .map(|s| s.id)
        .collect();
    // 油蜂与三彩蜂同为籽蜂×果蜂，油蜂在表中最前；黄花不在近旁，黄蜂不入选。
    assert_eq!(
        got,
        ["base:comb_oil", "base:comb_dye_red", "base:comb_dye_blue"]
    );
    assert_eq!(spin("base:comb_dye_red", 1), [("base:dye_red", 4)]);
}

#[test]
fn ferment_consumes_one_part_ethanol_on_mutation() {
    let s = species("base:comb_ferment").unwrap();
    let low = Site {
        humid: 2,
        nearby: &[],
        ethanol_quarters: 3,
    };
    assert!(!s.conds_met(&low));
    let ok = Site {
        ethanol_quarters: 6,
        ..low
    };
    assert!(s.conds_met(&ok));
    assert_eq!(settle_mutation(s, 6), 2);
    assert_eq!(settle_mutation(species("base:comb_sugar").unwrap(), 6), 6);
}

#[test]
fn wax_comb_spins_a_whole_wax_and_silk_a_whole_thread() {
    assert_eq!(spin("base:comb_wax", 1), [("base:beeswax", 4)]);
    assert_eq!(
        spin("base:comb_silk", 3),
        [("base:silk_thread", 12), ("base:beeswax", 3)]
    );
}
