//! 基因实验室玩法验收：读分片，驱动 `bio_genetics_lab` 公开接口。
//! 期望值按登记册说明列手工推导（1 份 = 120 微份；色环 12 档），不取自被测实现。

use mw_genome::bio_genetics_lab::*;
use mw_genome::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-genetics-lab/shard.json");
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

fn schema() -> Schema {
    Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap()
}

/// 基因位：0 品种，1 工效（slow 隐、steady 显、keen 隐），2 耐温（有序）。
fn bee(genes: [(u16, u16); 3]) -> Genome {
    Genome {
        genes: genes.map(|(first, second)| Gene { first, second }).to_vec(),
        identified: 0,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-genetics-lab"]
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
fn sampler_reads_expressed_allele_after_30_seconds() {
    let s = schema();
    // 工效为（keen 隐，steady 显），表现 steady（下标 1）
    let g = bee([(0, 0), (2, 1), (0, 0)]);
    assert_eq!(sample(&s, &g, 1, 300, (1_000, 31_000)), Ok((1, 180)));
    assert_eq!(
        sample(&s, &g, 1, 300, (1_000, 30_999)),
        Err(LabError::NotReady { left_ms: 1 })
    );
    assert_eq!(
        sample(&s, &g, 1, 119, (0, 30_000)),
        Err(LabError::Short { missing_micro: 1 })
    );
    assert_eq!(field("base:sampler_t2", "ms"), 30_000);
    assert_eq!(field("base:sampler_t2", "extract_micro"), 120);
}

#[test]
fn bank_registers_once_per_kind_locus_allele() {
    let s = schema();
    let mut bank = GeneBank::new();
    assert!(register_sample(&mut bank, &s, 1, 1));
    assert!(!register_sample(&mut bank, &s, 1, 1));
    assert!(register_sample(&mut bank, &s, 1, 2));
    assert_eq!(bank.progress(&s).0, 2);
}

#[test]
fn injector_needs_registered_allele_half_portion_and_60_seconds() {
    let s = schema();
    let mut bank = GeneBank::new();
    register_sample(&mut bank, &s, 1, 2);
    let mut g = bee([(0, 1), (0, 1), (0, 0)]);
    // 未登记的等位不能注入
    assert_eq!(
        inject_registered(&s, &bank, &mut g, (1, 1), 120, (0, 60_000)),
        Err(LabError::NotRegistered)
    );
    // 1/2 份 = 60 微份，载体液不足
    assert_eq!(
        inject_registered(&s, &bank, &mut g, (1, 2), 59, (0, 60_000)),
        Err(LabError::Short { missing_micro: 1 })
    );
    assert_eq!(
        inject_registered(&s, &bank, &mut g, (1, 2), 120, (0, 59_000)),
        Err(LabError::NotReady { left_ms: 1_000 })
    );
    assert_eq!(
        g.genes[1],
        Gene {
            first: 0,
            second: 1
        },
        "失败时个体不变"
    );
    assert_eq!(
        inject_registered(&s, &bank, &mut g, (1, 2), 120, (0, 60_000)),
        Ok(60)
    );
    assert_eq!(g.genes[1], Gene::pure(2), "两份等位都改为所选等位");
    assert!(g.is_identified(1));
    assert_eq!(field("base:injector_t2", "vector_micro"), 60);
}

#[test]
fn acclimator_four_doses_raise_one_step_capped_at_two() {
    let s = schema();
    let mut g = bee([(0, 0), (0, 0), (0, 0)]);
    let mut a = Acclimator::default();
    let mut agent = 1_200;
    for n in 1..=3 {
        assert_eq!(
            a.dose(&s, &mut g, 2, agent),
            Ok((false, agent - 120)),
            "第 {n} 次未升档"
        );
        agent -= 120;
    }
    assert_eq!(g.genes[2], Gene::pure(0));
    assert_eq!(a.dose(&s, &mut g, 2, agent), Ok((true, agent - 120)));
    agent -= 120;
    assert_eq!(g.genes[2], Gene::pure(1), "四次后容差加一档");
    assert_eq!(a.doses, 0);
    for _ in 0..4 {
        a.dose(&s, &mut g, 2, agent).unwrap();
        agent -= 120;
    }
    assert_eq!(g.genes[2], Gene::pure(2));
    assert_eq!(
        a.dose(&s, &mut g, 2, agent),
        Err(LabError::AtCap),
        "上限 2，不再消耗"
    );
    assert_eq!(
        a.dose(&s, &mut bee([(0, 0), (0, 0), (0, 0)]), 2, 119),
        Err(LabError::Short { missing_micro: 1 })
    );
    assert_eq!(field("base:acclimator_t3", "dose_ms"), 600_000);
}

#[test]
fn hue_mix_takes_shorter_arc_midpoint() {
    assert_eq!(hue_mix(2, 8), 5, "两弧等长，从母本沿递增方向取中点");
    assert_eq!(hue_mix(8, 2), 11, "母本为 8 时的等长弧中点");
    assert_eq!(hue_mix(11, 1), 0, "较短弧经过 0");
    assert_eq!(hue_mix(1, 11), 0);
    assert_eq!(hue_mix(4, 4), 4);
    assert_eq!(hue_mix(0, 4), 2);
    assert_eq!(hue_mix(4, 0), 2);
}

#[test]
fn hue_ids_follow_the_catalog_names() {
    assert_eq!(flower_id(0), "base:flower_red");
    assert_eq!(flower_id(3), "base:flower_lime");
    assert_eq!(dye_id(11), "base:dye_rose");
    for h in 0..HUE_COUNT {
        assert_eq!(field(&flower_id(h), "hue"), h);
        assert_eq!(field(&dye_id(h), "hue"), h);
    }
    assert_eq!(
        field("base:flower_red", "brightness_levels"),
        BRIGHTNESS_LEVELS
    );
}
