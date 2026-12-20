//! 世界与采掘 · 露头、探测器、钻机玩法验收（#759）。期望值由说明列与设计文档的例子推导。

use mw_oredist::world_ore::*;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

const GROUP: &str = "world-ore";

fn read(rel: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn shard() -> Vec<Value> {
    let v = read(&format!("../mw-content/data/shards/{GROUP}/shard.json"));
    assert_eq!(v["group"], GROUP);
    v["entries"].as_array().unwrap().clone()
}

fn entry(id: &str) -> Value {
    shard().into_iter().find(|e| e["id"] == id).unwrap()
}

fn dep(x: i64, z: i64, main: &str) -> DepositInfo {
    DepositInfo {
        center: [x, 20, z],
        main: main.into(),
        comp: vec![
            (main.into(), 7),
            ("ore_copper".into(), 2),
            ("ore_zinc".into(), 1),
        ],
        band: "mid".into(),
        remaining: 2000,
        root: [x, 19, z],
    }
}

#[test]
fn shard_ids_equal_plan() {
    let plan = read("../mw-content/data/shard-plan.json");
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 23);
    assert_eq!(have, want);
}

#[test]
fn detector_tiers_reveal_per_description() {
    // 范围 48、96、160；一级位置与主矿，二级加成分，三级加剩余块数与矿根。
    for (tier, range) in [(1u8, 48i64), (2, 96), (3, 160)] {
        let e = entry(&format!("base:detector_t{tier}"));
        assert_eq!(e["fields"]["range_blocks"], range);
        assert_eq!(e["tier"], tier);
        assert_eq!(e["fields"]["writes_survey_layer"], true);
        assert_eq!(detector_range(tier), Some(range));
    }
    assert_eq!(detector_range(0), None);
    assert_eq!(detector_range(4), None);
    // 距离 40、90、150、200：各级只看到范围内的。
    let ds = [
        dep(40, 0, "ore_iron"),
        dep(0, 90, "ore_coal"),
        dep(-150, 0, "ore_tin"),
        dep(200, 0, "ore_gold"),
    ];
    let o = [0, 64, 0];
    assert_eq!(scan(1, o, &ds).len(), 1);
    assert_eq!(scan(2, o, &ds).len(), 2);
    assert_eq!(scan(3, o, &ds).len(), 3);
    let r1 = &scan(1, o, &ds)[0];
    assert_eq!((r1.main.as_str(), r1.center), ("ore_iron", [40, 20, 0]));
    assert!(r1.comp.is_none() && r1.band.is_none() && r1.remaining.is_none() && r1.root.is_none());
    let r2 = &scan(2, o, &ds)[0];
    assert_eq!(r2.comp.as_ref().unwrap().len(), 3);
    assert_eq!(r2.band.as_deref(), Some("mid"));
    assert!(r2.remaining.is_none() && r2.root.is_none());
    let r3 = &scan(3, o, &ds)[0];
    assert_eq!(r3.remaining, Some(2000));
    assert_eq!(r3.root, Some([40, 19, 0]));
}

#[test]
fn detector_range_edge_is_inclusive_and_sorted() {
    let ds = [
        dep(48, 0, "ore_iron"),
        dep(49, 0, "ore_copper"),
        dep(0, 30, "ore_tin"),
    ];
    let got: Vec<_> = scan(1, [0, 0, 0], &ds)
        .into_iter()
        .map(|r| r.main)
        .collect();
    assert_eq!(got, ["ore_tin", "ore_iron"]);
    // (36, 32) 的平方距离 2320 > 48² = 2304，超出一级范围，二级可见。
    assert!(scan(1, [0, 0, 0], &[dep(36, 32, "ore_iron")]).is_empty());
    assert_eq!(scan(2, [0, 0, 0], &[dep(36, 32, "ore_iron")]).len(), 1);
}

#[test]
fn handheld_equals_tier_one() {
    let e = entry("base:detector_handheld");
    assert_eq!(e["tier"], 1);
    assert_eq!(e["fields"]["range_blocks"], 48);
    let ds = [dep(10, 10, "ore_iron"), dep(100, 0, "ore_coal")];
    assert_eq!(scan_handheld([0, 0, 0], &ds), scan(1, [0, 0, 0], &ds));
    assert_eq!(scan_handheld([0, 0, 0], &ds).len(), 1);
}

#[test]
fn outcrops_cover_the_eleven_main_ores() {
    let ores = [
        "iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz", "gold", "lead",
        "silver",
    ];
    for o in ores {
        let id = format!("base:outcrop_{o}");
        assert_eq!(
            outcrop_id(&format!("ore_{o}")).as_deref(),
            Some(id.as_str())
        );
        assert_eq!(
            outcrop_id(&format!("base:ore_{o}")).as_deref(),
            Some(id.as_str())
        );
        let e = entry(&id);
        assert_eq!(e["tier"], 0);
        assert_eq!(e["fields"]["main_ore"], format!("base:ore_{o}"));
    }
    assert_eq!(outcrop_id("ore_uranium"), None);
}

#[test]
fn drill_periods_match_description() {
    for (tier, ms) in [(1u8, 10_000u64), (2, 5_000), (3, 2_500)] {
        assert_eq!(drill_period_ms(tier), Some(ms));
        let e = entry(&format!("base:drill_t{tier}"));
        assert_eq!(e["fields"]["period_ms"], ms);
        assert_eq!(e["fields"]["recipes"][0]["ms"], ms);
        assert_eq!(
            e["fields"]["recipes"][0]["machine"],
            format!("base:drill_t{tier}")
        );
    }
    assert_eq!(drill_period_ms(4), None);
    for t in 4..=6 {
        let e = entry(&format!("base:drill_t{t}"));
        assert_eq!(e["provisional"], true);
        assert!(e["fields"].get("period_ms").is_none());
    }
}

#[test]
fn tier_one_drill_matches_design_walkthrough() {
    // 成分 7、2、1：前十块为 主主伴主主痕主主伴主，第 100 秒共 7、2、1。
    let first_ten = [0, 0, 1, 0, 0, 2, 0, 0, 1, 0];
    let mut once = Drill::new(1, &[7, 2, 1]).unwrap();
    assert_eq!(once.advance(100_000), first_ten);
    let mut stepped = Drill::new(1, &[7, 2, 1]).unwrap();
    let mut got = Vec::new();
    for _ in 0..100 {
        got.extend(stepped.advance(1_000));
    }
    assert_eq!(got, first_ten);
    assert_eq!((stepped.produced(), stepped.progress_ms()), (10, 0));
    let count = |i| got.iter().filter(|&&x| x == i).count();
    assert_eq!((count(0), count(1), count(2)), (7, 2, 1));
}

#[test]
fn drill_save_load_at_35_seconds() {
    let mut d = Drill::new(1, &[7, 2, 1]).unwrap();
    let early = d.advance(35_000);
    assert_eq!(early, [0, 0, 1]);
    assert_eq!((d.produced(), d.progress_ms()), (3, 5_000));
    let mut loaded = Drill::restore(1, &[7, 2, 1], d.produced(), d.progress_ms()).unwrap();
    assert_eq!(loaded.advance(4_999), Vec::<usize>::new());
    assert_eq!(loaded.advance(1), [0]);
    assert_eq!(d.advance(5_000), [0]);
    assert!(Drill::restore(1, &[7, 2, 1], 3, 10_000).is_none());
}

#[test]
fn higher_tiers_scale_and_ms_steps_agree() {
    // 二级 50 秒、三级 25 秒都是 10 块；三级 100 秒 40 块，权重 7、2、1 的整轮计数为 28、8、4。
    for (tier, secs) in [(1u8, 100u64), (2, 50), (3, 25)] {
        let mut d = Drill::new(tier, &[7, 2, 1]).unwrap();
        assert_eq!(d.advance(secs * 1_000).len(), 10);
    }
    let mut a = Drill::new(3, &[7, 2, 1]).unwrap();
    let all = a.advance(100_000);
    assert_eq!(all.len(), 40);
    for (i, want) in [28usize, 8, 4].into_iter().enumerate() {
        assert_eq!(all.iter().filter(|&&x| x == i).count(), want);
    }
    let mut b = Drill::new(3, &[7, 2, 1]).unwrap();
    let mut got = Vec::new();
    for _ in 0..100_000 {
        got.extend(b.advance(1));
    }
    assert_eq!(got, all);
    assert!(Drill::new(3, &[0, 0]).unwrap().advance(10_000).is_empty());
    assert!(Drill::with_period(0, &[1]).is_none());
}
