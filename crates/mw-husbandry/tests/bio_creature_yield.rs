//! 生物产出玩法验收：读分片，驱动 `bio_creature_yield` 公开接口。
//! 期望值按登记册说明列手工推导（周期数×千分件÷1000，份=120 微份），不取自被测实现。

use mw_genome::Capacity;
use mw_husbandry::bio_creature_yield::*;
use mw_husbandry::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-creature-yield/shard.json");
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

fn defs() -> Vec<AnimalDef> {
    vec![
        Livestock::Dairy.def(600_000, 1_200_000),
        Livestock::Fleece.def(600_000, 1_200_000),
        Livestock::Fowl.def(600_000, 1_200_000),
    ]
}

fn trough(item: &str, n: u32) -> Trough {
    Trough([(item.to_owned(), n)].into())
}

fn produced(ev: &[PenEvent]) -> Vec<(u64, String, u32)> {
    ev.iter()
        .filter_map(|e| match e {
            PenEvent::Produced { at_ms, item, n } => Some((*at_ms, item.clone(), *n)),
            _ => None,
        })
        .collect()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-creature-yield"]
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
    assert_eq!(want.len(), 18);
}

#[test]
fn fence_gives_one_adult_per_four_cells() {
    assert_eq!(fence_capacity(3), 0);
    assert_eq!(fence_capacity(4), 1);
    assert_eq!(fence_capacity(11), 2);
    let mut pen = Pen::new(11);
    assert_eq!(pen_wild_herd(&mut pen, 0, 0), Ok(()));
    assert_eq!(pen_wild_herd(&mut pen, 1, 0), Ok(()));
    assert_eq!(pen_wild_herd(&mut pen, 2, 0), Err(PenErr::Full));
    assert_eq!((pen.adults(0), pen.adults(1), pen.occupied()), (1, 1, 2));
    assert_eq!(field("base:pen_fence", "cells_per_adult"), 4);
}

#[test]
fn dairy_five_minutes_one_fodder_one_milk() {
    let d = defs();
    let mut pen = Pen::new(4);
    pen_wild_herd(&mut pen, 0, 0).unwrap();
    // 3 份草料 = 360 微份，够 3 个周期；每周期 1,000 千分件即 1 件鲜奶
    let mut t = trough("base:fodder", 360);
    let ev = pen.advance_to(1_500_000, &d, &mut t, 100, &Capacity(100));
    let got = produced(&ev);
    assert_eq!(got.len(), 3);
    assert_eq!(got[0], (300_000, "base:milk".into(), 1));
    assert_eq!(got[2], (900_000, "base:milk".into(), 1));
    assert_eq!(t, trough("base:fodder", 0));
    assert!(ev.contains(&PenEvent::Paused {
        at_ms: 900_000,
        species: 0,
        why: PenStall::Feed { missing_micro: 120 }
    }));
    assert_eq!(field("base:animal_dairy", "cycle_ms"), 300_000);
}

#[test]
fn fleece_ten_minutes_two_pieces() {
    let d = defs();
    let mut pen = Pen::new(4);
    pen_wild_herd(&mut pen, 1, 0).unwrap();
    let mut t = trough("base:fodder", 240);
    let ev = pen.advance_to(1_200_000, &d, &mut t, 100, &Capacity(100));
    assert_eq!(
        produced(&ev),
        vec![
            (600_000, "base:fleece".into(), 2),
            (1_200_000, "base:fleece".into(), 2)
        ]
    );
    assert_eq!(t, trough("base:fodder", 0));
    assert_eq!(
        field("base:animal_fleece", "product"),
        serde_json::json!({"item": "base:fleece", "milli": 2000})
    );
}

#[test]
fn fowl_four_minutes_quarter_portion_per_cycle() {
    let d = defs();
    let mut pen = Pen::new(4);
    pen_wild_herd(&mut pen, 2, 0).unwrap();
    // 1/4 份 = 30 微份；周期开头扣料：0、240k、480k、720k、960k 共 5 次开始，4 次完成
    let mut t = trough("grain", 150);
    let ev = pen.advance_to(1_000_000, &d, &mut t, 100, &Capacity(100));
    let got = produced(&ev);
    assert_eq!(got.len(), 4);
    assert_eq!(got[3], (960_000, "base:egg".into(), 1));
    assert_eq!(t, trough("grain", 0), "5 次开始共扣 150 微份");
}

struct Io {
    medium: u32,
    taken: u32,
}

impl PodIo for Io {
    fn power_w(&self) -> u32 {
        128
    }
    fn space(&self) -> &dyn mw_genome::Space {
        &Capacity(1000)
    }
    fn take_medium(&mut self, _: &str, micro: u32) -> bool {
        if self.medium < micro {
            return false;
        }
        self.medium -= micro;
        self.taken += micro;
        true
    }
}

fn archive() -> Archive {
    let drop = |item: &str, rate_milli, simulable| Drop {
        item: item.into(),
        rate_milli,
        simulable,
    };
    sampled_archive(
        "test_walker",
        vec![
            drop("base:bone_shard", 1500, true),
            drop("base:silk_thread", 600, true),
            drop("rare_crown", 1, false),
        ],
    )
}

#[test]
fn sim_pod_ten_cycles_in_300_seconds() {
    let def = sim_pod_def();
    assert_eq!(
        (def.cycle_ms, def.power_w, def.medium_micro),
        (30_000, 128, 30)
    );
    let mut pod = Pod::new();
    pod.set_archive(Some("test_walker".into()));
    let mut io = Io {
        medium: 600,
        taken: 0,
    };
    let rep = pod.advance_to(300_000, &def, &[archive()], &mut io);
    // 10 个周期：骨片 10×1500÷1000=15，丝线 10×600÷1000=6，无不可模拟项
    assert_eq!(
        rep.produced,
        vec![
            ("base:bone_shard".to_owned(), 15),
            ("base:silk_thread".to_owned(), 6)
        ]
    );
    assert_eq!(io.taken, 300, "每周期 1/4 份，共 2.5 份 = 300 微份");
    assert_eq!(rep.power_ms, 300_000 * 128);
}

#[test]
fn sim_pod_result_is_independent_of_step_size() {
    let def = sim_pod_def();
    let run = |steps: &[u64]| {
        let mut pod = Pod::new();
        pod.set_archive(Some("test_walker".into()));
        let mut io = Io {
            medium: 600,
            taken: 0,
        };
        let mut total = std::collections::BTreeMap::new();
        for &t in steps {
            for (k, n) in pod.advance_to(t, &def, &[archive()], &mut io).produced {
                *total.entry(k).or_insert(0u32) += n;
            }
        }
        (
            total,
            pod.remainder("base:bone_shard"),
            pod.remainder("base:silk_thread"),
        )
    };
    let whole = run(&[300_000]);
    let split = run(&[1_000, 145_000, 145_001, 300_000]);
    assert_eq!(whole, split);
}

#[test]
fn creature_defs_match_the_shard() {
    assert_eq!(Livestock::Dairy.feed(), ("base:fodder", 120));
    assert_eq!(Livestock::Fowl.feed().1, 30);
    assert_eq!(field("base:animal_fowl", "feed")["micro"], 30);
    assert_eq!(field("base:sim_pod_t4", "power_per_s"), 128);
    assert_eq!(Livestock::Fleece.wild_id(), "base:wild_herd_fleece");
}
