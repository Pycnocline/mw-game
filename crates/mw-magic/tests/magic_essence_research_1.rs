//! 谐质与研究（上）玩法验收：读分片，驱动 `magic_essence_research_1`。
//! 期望值取自 Issue 说明列（合谐配比、瓶 16 谐、锅 4 种各 20 等）并手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_essence_research_1::*;
use mw_magic::{Essence, Spectrum, Zone};
use std::collections::BTreeMap;

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-essence-research-1/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-essence-research-1").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 30);
}

#[test]
fn compound_pairs_follow_issue_and_data() {
    use Essence::*;
    // 说明列：韧=刚流，铸=刚炽，锈=刚蚀，汽=流炽，淤=流蚀，烬=炽蚀。
    let table = [
        ("tough", Rigid, Flow, Tough),
        ("cast", Rigid, Heat, Cast),
        ("rust", Rigid, Decay, Rust),
        ("steam", Flow, Heat, Steam),
        ("silt", Flow, Decay, Silt),
        ("cinder", Heat, Decay, Ash),
    ];
    let s = shard();
    for (name, a, b, out) in table {
        assert_eq!(mix(a, b), Some(out));
        assert_eq!(mix(b, a), Some(out));
        assert!(!splits_to_base(out));
        let e = s
            .entries
            .iter()
            .find(|e| e.id == format!("base:essence_{name}"));
        let e = e.unwrap();
        assert_eq!(e.fields["essence"], out.key());
        assert_eq!(e.fields["splittable"], false);
        let r = &e.fields["recipes"][0];
        assert_eq!(r["outputs"][format!("base:essence_{name}")], 2);
        assert_eq!(r["inputs"].as_object().unwrap().len(), 2);
        assert_eq!(r["machine"], "base:essence_mixer");
        assert!(e.provisional);
    }
    assert_eq!(mix(Rigid, Rigid), None);
    assert_eq!(mix(Tough, Rigid), None);
}

#[test]
fn mixer_makes_two_per_second_and_costs_five() {
    let mut m = Mixer::new(Essence::Tough, 8).unwrap();
    assert_eq!(m.feed(Essence::Rigid, 3), 0);
    assert_eq!(m.feed(Essence::Flow, 3), 0);
    assert_eq!(m.feed(Essence::Heat, 1), 1, "非配方输入不收");
    let mut energy = 12;
    m.step(1000, &mut energy);
    assert_eq!((m.store[Essence::Tough], energy), (2, 7));
    m.step(2000, &mut energy);
    assert_eq!(m.store[Essence::Tough], 4);
    assert_eq!(energy, 2, "12 - 2 × 5");
    assert_eq!(m.store[Essence::Rigid], 1);
    m.step(5000, &mut energy);
    assert_eq!(m.store[Essence::Tough], 4, "能量不足 5 不开工");
    assert_eq!(m.drain(3), 3);
}

#[test]
fn mixer_split_steps_match_one_step_and_full_output_blocks() {
    let fed = || {
        let mut m = Mixer::new(Essence::Rust, 4).unwrap();
        m.feed(Essence::Rigid, 4);
        m.feed(Essence::Decay, 4);
        m
    };
    let (mut a, mut c) = (fed(), fed());
    let (mut ea, mut ec) = (100, 100);
    a.step(2500, &mut ea);
    for _ in 0..25 {
        c.step(100, &mut ec);
    }
    assert_eq!(a, c);
    assert_eq!(ea, ec);
    // 仓容 4：两次合成后输出已满，第三次不开工。
    a.step(10_000, &mut ea);
    assert_eq!(a.store[Essence::Rust], 4);
    assert_eq!(a.store[Essence::Rigid], 2);
}

#[test]
fn research_samples_are_shared_and_unlock_by_sum() {
    let mut r = Research::default();
    let iron = Spectrum::new(&[(Essence::Rigid, 6)]);
    let wood = Spectrum::new(&[(Essence::Flow, 3), (Essence::Rigid, 1)]);
    assert!(r.register("iron", iron));
    assert!(!r.register("iron", iron), "同一物品只登记一次");
    assert!(r.register("wood", wood));
    assert_eq!(r.sample_count(), 2);
    assert_eq!(
        r.total(),
        Spectrum::new(&[(Essence::Rigid, 7), (Essence::Flow, 3)])
    );
    let need = Spectrum::new(&[(Essence::Rigid, 8), (Essence::Flow, 3)]);
    assert_eq!(
        r.unlock("base:research_essence_basic", &need),
        Err(Spectrum::new(&[(Essence::Rigid, 1)]))
    );
    assert!(!r.is_unlocked("base:research_essence_basic"));
    r.register("stone", Spectrum::new(&[(Essence::Rigid, 2)]));
    assert_eq!(r.unlock("base:research_essence_basic", &need), Ok(()));
    assert!(r.is_unlocked("base:research_essence_basic"));
}

#[test]
fn vial_holds_sixteen_of_one_kind() {
    let mut v = Vial::default();
    assert_eq!(v.fill(Essence::Flow, 10), 0);
    assert_eq!(v.fill(Essence::Heat, 3), 3, "只装一种");
    assert_eq!(v.fill(Essence::Flow, 10), 4, "16 封顶");
    assert_eq!(v.content(), Some((Essence::Flow, 16)));
    assert_eq!(v.pour(10), Some((Essence::Flow, 10)));
    assert_eq!(v.pour(10), Some((Essence::Flow, 6)));
    assert_eq!(v.pour(10), None);
    assert_eq!(v.fill(Essence::Heat, 1), 0, "倒空后可换种类");
    let e = shard()
        .entries
        .into_iter()
        .find(|e| e.id == "base:essence_vial");
    assert_eq!(e.unwrap().fields["capacity"], 16);
}

#[test]
fn pot_takes_half_up_to_four_kinds_of_twenty() {
    let mut p = Pot::default();
    let item = Spectrum::new(&[(Essence::Rigid, 9), (Essence::Flow, 40), (Essence::Heat, 1)]);
    assert_eq!(p.absorb(&item), Ok(()));
    // 一半向下取整：刚 4、流 20、炽 0。
    assert_eq!(
        p.stored,
        Spectrum::new(&[(Essence::Rigid, 4), (Essence::Flow, 20)])
    );
    let before = p.stored;
    assert_eq!(
        p.absorb(&Spectrum::new(&[(Essence::Flow, 2)])),
        Err(PotError::Full(Essence::Flow))
    );
    assert_eq!(p.stored, before, "放不下整件拒绝");
    let many = Spectrum::new(&[(Essence::Heat, 2), (Essence::Decay, 2), (Essence::Tough, 2)]);
    assert_eq!(p.absorb(&many), Err(PotError::TooManyKinds));
}

#[test]
fn workbench_extra_essence_shows_missing_without_deducting() {
    let need = Spectrum::new(&[(Essence::Cast, 4), (Essence::Rigid, 2)]);
    let mut supply = Spectrum::new(&[(Essence::Cast, 3), (Essence::Rigid, 5)]);
    assert_eq!(
        take_extra(&need, &mut supply),
        Err(Spectrum::new(&[(Essence::Cast, 1)]))
    );
    assert_eq!(
        supply,
        Spectrum::new(&[(Essence::Cast, 3), (Essence::Rigid, 5)])
    );
    supply[Essence::Cast] = 4;
    assert_eq!(take_extra(&need, &mut supply), Ok(()));
    assert_eq!(supply, Spectrum::new(&[(Essence::Rigid, 3)]));
}

#[test]
fn field_meter_and_scanner_report_state() {
    let mut z = Zone::new(100, 3);
    z.step(1000, &mut []);
    assert_eq!(
        read_zone(&z),
        FieldReading {
            cur: 100,
            cap: 100,
            regen_per_s: 3
        }
    );
    let mut spectra = BTreeMap::new();
    spectra.insert("iron".to_string(), Spectrum::new(&[(Essence::Rigid, 6)]));
    assert_eq!(
        scan(&spectra, "iron"),
        Some(Spectrum::new(&[(Essence::Rigid, 6)]))
    );
    assert_eq!(scan(&spectra, "air"), None);
}

#[test]
fn pedestal_and_research_entries_match_issue() {
    let s = shard();
    let get = |id: &str| s.entries.iter().find(|e| e.id == id).unwrap();
    assert_eq!(
        get("base:infusion_pedestal_side").fields["max_per_table"],
        mw_magic::MAX_SIDE
    );
    assert_eq!(get("base:essence_pot").fields["per_kind_cap"], POT_KIND_CAP);
    assert_eq!(get("base:essence_pot").fields["kinds"], POT_KINDS);
    assert_eq!(get("base:essence_tower").tier, Some(1));
    assert_eq!(
        get("base:research_ritual_basic").fields["unlocks_names"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(
        get("base:research_automation_arm").fields["unlocks_names"][0],
        "机械臂"
    );
}
