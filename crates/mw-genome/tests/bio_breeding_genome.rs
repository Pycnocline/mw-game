//! 育种基因玩法验收：读分片，驱动 `bio_breeding_genome` 公开接口。
//! 期望值按登记册说明列手工推导（温度带 寒0 凉1 温2 暖3 炽4；千分件按 周期数×产出÷1000），不取自被测实现。

use mw_genome::bio_breeding_genome::*;
use mw_genome::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-breeding-genome/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn field(id: &str, key: &str) -> Value {
    let s = shard();
    let e = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    e.unwrap()["fields"][key].clone()
}

fn c(temp: u8, humid: u8) -> Climate {
    Climate { temp, humid }
}

fn tree_schema() -> Schema {
    let loci: Vec<String> = ["species", "growth", "fruit", "volume", "temp_tol"]
        .iter()
        .map(|id| format!(r#"{{"id":"{id}","alleles":[{{"id":"a","dominant":true}},{{"id":"b","dominant":false}}]}}"#))
        .collect();
    Schema::from_json(&format!(r#"{{"kind":"tree","loci":[{}]}}"#, loci.join(","))).unwrap()
}

fn genome(n: usize, pick: u16) -> Genome {
    Genome {
        genes: vec![Gene::pure(pick); n],
        identified: 0,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-breeding-genome"]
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
    assert_eq!(want.len(), 34);
}

#[test]
fn resin_tree_warm_to_scorching_and_humid() {
    assert!(Tree::Resin.grows_in(c(3, 2)));
    assert!(Tree::Resin.grows_in(c(4, 2)));
    assert!(!Tree::Resin.grows_in(c(2, 2)), "温不在暖至炽");
    assert!(!Tree::Resin.grows_in(c(3, 1)), "常湿度不是湿润区");
    let w = Tree::Resin.temp_window();
    assert!(
        w.check(c(2, 2)).is_ok() && w.check(c(4, 2)).is_ok(),
        "暖±1 即 温至炽"
    );
    assert!(w.check(c(1, 2)).is_err());
    assert_eq!(Tree::Resin.main_output(), "resin");
    assert_eq!(
        field("base:sapling_resin", "band"),
        serde_json::json!([3, 4])
    );
    assert_eq!(field("base:sapling_resin", "humid_min"), 2);
}

#[test]
fn fruit_tree_cool_to_warm() {
    for t in 1..=3 {
        assert!(Tree::Fruit.grows_in(c(t, 0)), "温度 {t} 应在凉至暖");
    }
    assert!(!Tree::Fruit.grows_in(c(0, 1)) && !Tree::Fruit.grows_in(c(4, 1)));
    let w = Tree::Fruit.temp_window();
    assert!(
        w.check(c(1, 1)).is_ok() && w.check(c(3, 1)).is_ok(),
        "温±1 即 凉至暖"
    );
    assert!(w.check(c(0, 1)).is_err() && w.check(c(4, 1)).is_err());
    assert_eq!(Tree::Fruit.main_output(), "wild_fruit");
    assert_eq!(field("base:sapling_fruit", "temp_center"), 2);
}

#[test]
fn frost_tree_cold_to_cool() {
    assert!(Tree::Frost.grows_in(c(0, 1)) && Tree::Frost.grows_in(c(1, 1)));
    assert!(!Tree::Frost.grows_in(c(2, 1)));
    let w = Tree::Frost.temp_window();
    assert!(w.check(c(0, 1)).is_ok() && w.check(c(1, 1)).is_ok());
    assert!(w.check(c(2, 1)).is_err(), "寒±1 上限为凉");
    assert_eq!(Tree::Frost.main_output(), "wood");
    assert_eq!(Tree::Palm.band(), (3, 4));
}

#[test]
fn tree_schema_has_five_loci_and_mixed_sapling_inherits() {
    let s = tree_schema();
    assert!(tree_schema_ok(&s));
    let a = genome(5, 0);
    let b = genome(5, 1);
    let kid = mixed_sapling(
        &s,
        &a,
        &b,
        &mut KeyedRoller {
            seed: 7,
            subject: 1,
            event: 2,
        },
    );
    assert!(kid.validate(&s).is_ok());
    for g in &kid.genes {
        assert!(g.first <= 1 && g.second <= 1);
    }
}

#[test]
fn apiary_cycle_and_comb_yield() {
    assert_eq!(APIARY_WOOD_CYCLE_MS, 20_000);
    assert_eq!(cycles_elapsed(1_000, 1_000 + 100_000), 5);
    assert_eq!(cycles_elapsed(1_000, 1_000 + 19_999), 0);
    assert_eq!(cycles_elapsed(5_000, 1_000), 0);
    let (mut a, mut p) = (Accum::default(), Accum::default());
    // 原野 400 千分件，5 周期共 2000，整 2 件
    assert_eq!(comb_yield(Breed::Field, 5, 100, &mut a, &mut p), (2, 0));
    // 林荫 350，4 周期 1400：1 件余 400
    let (mut a, mut p) = (Accum::default(), Accum::default());
    assert_eq!(comb_yield(Breed::Shade, 4, 100, &mut a, &mut p), (1, 0));
    assert_eq!(a.rem, 40_000);
    // 花蜜 300 与蜂胶 100，10 周期：3 件蜂巢，1 件蜂胶
    let (mut a, mut p) = (Accum::default(), Accum::default());
    assert_eq!(comb_yield(Breed::Nectar, 10, 100, &mut a, &mut p), (3, 1));
    assert_eq!(
        field("base:comb_nectar", "extra_milli"),
        serde_json::json!({"base:propolis": 100})
    );
}

#[test]
fn wild_hive_breed_follows_climate() {
    assert_eq!(wild_hive_breed(c(2, 1)), Breed::Field);
    assert_eq!(wild_hive_breed(c(1, 2)), Breed::Shade);
    assert_eq!(wild_hive_breed(c(1, 1)), Breed::Field, "距离相等取原野");
    assert_eq!(wild_hive_harvest(3), (1, 3));
    assert_eq!(Breed::Nectar.center(), c(3, 1));
}

#[test]
fn identify_bench_spends_one_quarter_once() {
    let mut g = genome(6, 0);
    assert_eq!(identify_at_bench(&mut g, 2, 3), Ok(2));
    assert!(g.is_identified(2) && !g.is_identified(3));
    assert_eq!(identify_at_bench(&mut g, 2, 2), Err(IdentifyError::Known));
    assert_eq!(identify_at_bench(&mut g, 3, 0), Err(IdentifyError::NoHoney));
    assert_eq!(identify_at_bench(&mut g, 9, 5), Err(IdentifyError::NoLocus));
    assert_eq!(field("base:identify_bench", "honey_quarters"), 1);
}

#[test]
fn hoods_shift_one_band_and_clamp() {
    assert_eq!(Hood::TempUp.apply(c(2, 1)), c(3, 1));
    assert_eq!(Hood::TempDown.apply(c(0, 1)), c(0, 1));
    assert_eq!(Hood::HumidUp.apply(c(2, 2)), c(2, 2));
    assert_eq!(Hood::HumidDown.apply(c(2, 2)), c(2, 1));
    // 寒带蜂箱装升温罩后，凉耐受的林荫蜂种才能工作
    assert!(Tree::Frost.grows_in(Hood::TempUp.apply(c(0, 1))));
}

#[test]
fn farm_area_side_five_to_fifteen() {
    assert_eq!(farm_area(5, 5), Ok(25));
    assert_eq!(farm_area(15, 7), Ok(105));
    assert_eq!(farm_area(4, 9), Err(FarmSize { side: 4 }));
    assert_eq!(farm_area(9, 16), Err(FarmSize { side: 16 }));
    assert_eq!(field("base:farm_manager_t2", "side_max"), 15);
}

#[test]
fn queen_forms_from_valid_pair_only() {
    let s = tree_schema();
    assert!(form_queen(&s, genome(5, 0), genome(5, 1)).is_ok());
    assert!(form_queen(&s, genome(4, 0), genome(5, 1)).is_err());
    assert_eq!(BEE_LOCI, 6);
}
