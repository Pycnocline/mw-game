//! 谐质与研究（下）玩法验收：读分片，驱动 `magic_essence_research_2`。
//! 期望值取自 Issue 说明列（9 区、稳定度 50、韧铸各 10）并手工推导。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_magic::magic_essence_research_2::*;
use mw_magic::{Essence, Spectrum, Zone, MAX_SIDE};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/magic-essence-research-2/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("magic-essence-research-2").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 11);
}

#[test]
fn surveyor_reads_own_and_eight_neighbours_for_free() {
    let mut zones: Vec<Zone> = (0..8).map(|i| Zone::new(100 + i, 1 + i)).collect();
    zones[0].step(1000, &mut []);
    let own = Zone::new(500, 7);
    let mut refs: [Option<&Zone>; SURVEY_ZONES] = [None; SURVEY_ZONES];
    for (slot, z) in [0, 1, 2, 3, 5, 6, 7].into_iter().zip(&zones) {
        refs[slot] = Some(z);
    }
    refs[4] = Some(&own);
    let r = survey(&refs);
    assert_eq!(r.len(), 9);
    assert_eq!(
        r[4],
        Some(ZoneReading {
            cur: 500,
            cap: 500,
            regen_per_s: 7
        })
    );
    assert_eq!(
        r[0],
        Some(ZoneReading {
            cur: 100,
            cap: 100,
            regen_per_s: 1
        })
    );
    assert_eq!(r[8], None, "没有谐场的区不显示");
    assert_eq!(SURVEYOR_ENERGY, 0);
    let e = shard()
        .entries
        .into_iter()
        .find(|e| e.id == "base:field_surveyor");
    let e = e.unwrap();
    assert_eq!(e.fields["zones"], 9);
    assert_eq!(e.fields["energy"], 0);
    assert!(e.provisional);
}

#[test]
fn crystal_manifest_is_tough_ten_cast_ten() {
    let need = crystal_need();
    assert_eq!(
        need,
        Spectrum::new(&[(Essence::Tough, 10), (Essence::Cast, 10)])
    );
    assert_eq!(need.total(), 20);
    let e = shard()
        .entries
        .into_iter()
        .find(|e| e.id == "base:resonance_crystal");
    let e = e.unwrap();
    assert_eq!(e.fields["manifest"]["tough"], 10);
    assert_eq!(e.fields["manifest"]["cast"], 10);
    assert_eq!(e.fields["stability"], 50);
    assert_eq!(e.tier, Some(2));
    assert!(e.provisional);
}

#[test]
fn crystal_needs_stability_fifty() {
    // 基准 40，每对 +10，每个落单 -15（见注谐规则）：一对恰为 50，可以开始。
    let mut side: [Option<&str>; MAX_SIDE] = [None; MAX_SIDE];
    let err = start_crystal(&side).unwrap_err();
    assert_eq!((err.value, err.deficit()), (40, 10));
    side[0] = Some("a");
    side[4] = Some("a");
    assert_eq!(crystal_stability(&side).value, 50);
    let mut inf = start_crystal(&side).unwrap();
    // 每次拿一部分：韧 6、铸 10，再补韧；全齐才算完成。
    let mut supply = Spectrum::new(&[(Essence::Tough, 6), (Essence::Cast, 10)]);
    assert!(!inf.pull(&mut supply));
    assert_eq!(inf.missing(), Spectrum::new(&[(Essence::Tough, 4)]));
    let mut more = Spectrum::new(&[(Essence::Tough, 9)]);
    assert!(inf.pull(&mut more));
    assert_eq!(more[Essence::Tough], 5);
    // 一对加一个落单：50 - 15 = 35，不够。
    side[1] = Some("b");
    assert!(start_crystal(&side).is_err());
}

#[test]
fn research_entries_name_their_unlocks() {
    let s = shard();
    let names = |id: &str| -> Vec<String> {
        let e = s.entries.iter().find(|e| e.id == id).unwrap();
        let v = e.fields["unlocks_names"].as_array().unwrap();
        v.iter().map(|x| x.as_str().unwrap().to_string()).collect()
    };
    assert_eq!(names("base:research_overcharge"), ["超限台"]);
    assert_eq!(names("base:research_merge_equip"), ["合并台"]);
    assert_eq!(names("base:research_augment"), ["改装舱"]);
    assert_eq!(names("base:research_replicate"), ["复制舱"]);
    assert_eq!(names("base:research_wand_craft"), ["棒身", "端帽"]);
    assert_eq!(names("base:research_corrupt_alloy"), ["蚀钢", "蚀钢工具"]);
    assert_eq!(names("base:research_weaving").len(), 5);
}

#[test]
fn unlock_set_reports_missing_research() {
    let mut u = Unlocks::default();
    assert!(u.grant("base:research_weaving"));
    assert!(!u.grant("base:research_weaving"));
    assert!(u.has("base:research_weaving"));
    let need = [
        "base:research_weaving",
        "base:research_overcharge",
        "base:research_augment",
    ];
    assert_eq!(
        u.missing(&need),
        ["base:research_augment", "base:research_overcharge"]
    );
    u.grant("base:research_augment");
    u.grant("base:research_overcharge");
    assert!(u.missing(&need).is_empty());
}
