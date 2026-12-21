//! 研究台站点的契约。需求值取自暂定表，期望值手算。

use mw_mod_magic::{research_need, ResearchDesk};
use mw_runtime::sites::Site;

#[test]
fn unlock_needs_enough_samples_and_reports_the_gap() {
    let mut d = ResearchDesk::place(&[]).unwrap();
    // 基础谐质研究要求 rigid 4、flow 4。登记两件样本：rigid 3，flow 2 + rigid 1。
    assert_eq!(
        d.edit("register", &["base:iron_ingot", "rigid", "3"])
            .unwrap(),
        [1]
    );
    assert_eq!(
        d.edit("register", &["base:stone", "flow", "2", "rigid", "1"])
            .unwrap(),
        [1]
    );
    // 合计 rigid 4、flow 2，缺 flow 2。
    assert_eq!(
        d.edit("unlock", &["base:research_essence_basic"])
            .unwrap_err(),
        "缺口：flow=2"
    );
    assert!(d.view().unlocked.is_empty());
    d.edit("register", &["base:water_bucket", "flow", "2"])
        .unwrap();
    d.edit("unlock", &["base:research_essence_basic"]).unwrap();
    assert!(d.view().unlocked.contains("base:research_essence_basic"));
    // 重复确认无副作用。
    d.edit("unlock", &["base:research_essence_basic"]).unwrap();
    assert_eq!(d.view().unlocked.len(), 1);
}

#[test]
fn duplicate_sample_is_not_counted_twice() {
    let mut d = ResearchDesk::place(&[]).unwrap();
    d.edit("register", &["base:iron_ingot", "rigid", "3"])
        .unwrap();
    assert_eq!(
        d.edit("register", &["base:iron_ingot", "rigid", "3"])
            .unwrap(),
        [0]
    );
    assert_eq!(d.view().samples, 1);
    assert_eq!(d.view().total[mw_magic::Essence::Rigid], 3);
}

#[test]
fn bad_input_is_rejected() {
    let mut d = ResearchDesk::place(&[]).unwrap();
    assert!(ResearchDesk::place(&["x"]).is_err());
    assert!(d.edit("register", &["base:a", "nope", "1"]).is_err());
    assert!(d.edit("register", &["base:a", "rigid", "0"]).is_err());
    assert!(d
        .edit("register", &["base:a", "rigid", "1", "rigid", "2"])
        .is_err());
    assert!(d.edit("register", &["base:a"]).is_err());
    assert_eq!(
        d.edit("unlock", &["base:research_nothing"]).unwrap_err(),
        "未知研究项"
    );
    assert!(research_need("base:research_ritual_basic").is_some());
}

#[test]
fn save_round_trip_keeps_samples_and_unlocks() {
    let mut d = ResearchDesk::place(&[]).unwrap();
    d.edit("register", &["base:iron_ingot", "rigid", "4", "flow", "4"])
        .unwrap();
    d.edit("unlock", &["base:research_essence_basic"]).unwrap();
    let back = ResearchDesk::decode(&d.encode()).unwrap();
    assert_eq!(back, d);
    assert_eq!(back.view(), d.view());
    let bytes = d.encode();
    assert!(ResearchDesk::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(ResearchDesk::decode(&extra).is_err());
    assert_eq!(d.dismantle(None).unwrap(), b"samples:1");
}
