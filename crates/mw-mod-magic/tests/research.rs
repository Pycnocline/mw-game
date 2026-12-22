//! 团队研究的契约。需求值取自暂定表，期望值手算。

use mw_magic::Essence;
use mw_mod_magic::{research_need, TeamResearch};
use mw_runtime::System;

fn run(r: &mut TeamResearch, cmd: &str) -> Result<Vec<u8>, String> {
    r.command(0, cmd.as_bytes())
}

#[test]
fn unlock_needs_enough_samples_and_reports_the_gap() {
    let mut r = TeamResearch::default();
    // 基础谐质研究要求 rigid 4、flow 4。登记两件样本：rigid 3，flow 2 + rigid 1。
    assert_eq!(
        run(&mut r, "register base:iron_ingot rigid 3").unwrap(),
        [1]
    );
    assert_eq!(
        run(&mut r, "register base:stone flow 2 rigid 1").unwrap(),
        [1]
    );
    // 合计 rigid 4、flow 2，缺 flow 2。
    assert_eq!(
        run(&mut r, "unlock base:research_essence_basic").unwrap_err(),
        "缺口：flow=2"
    );
    assert!(!r.is_unlocked("base:research_essence_basic"));
    run(&mut r, "register base:water_bucket flow 2").unwrap();
    run(&mut r, "unlock base:research_essence_basic").unwrap();
    assert!(r.is_unlocked("base:research_essence_basic"));
    // 重复确认无副作用。
    run(&mut r, "unlock base:research_essence_basic").unwrap();
    assert_eq!(r.samples(), 3);
}

#[test]
fn availability_lists_what_is_still_locked() {
    let mut r = TeamResearch::default();
    run(&mut r, "register base:iron_ingot rigid 4 flow 4").unwrap();
    run(&mut r, "unlock base:research_essence_basic").unwrap();
    let need = [
        "base:research_ritual_basic",
        "base:research_essence_basic",
        "base:research_ritual_basic",
    ];
    assert_eq!(r.missing(&need), ["base:research_ritual_basic"]);
    assert!(r.missing(&["base:research_essence_basic"]).is_empty());
}

#[test]
fn duplicate_sample_is_not_counted_twice() {
    let mut r = TeamResearch::default();
    run(&mut r, "register base:iron_ingot rigid 3").unwrap();
    assert_eq!(
        run(&mut r, "register base:iron_ingot rigid 3").unwrap(),
        [0]
    );
    assert_eq!(r.samples(), 1);
    assert_eq!(r.total()[Essence::Rigid], 3);
}

#[test]
fn bad_input_is_rejected() {
    let mut r = TeamResearch::default();
    assert!(run(&mut r, "register base:a nope 1").is_err());
    assert!(run(&mut r, "register base:a rigid 0").is_err());
    assert!(run(&mut r, "register base:a rigid 1 rigid 2").is_err());
    assert!(run(&mut r, "register base:a").is_err());
    assert_eq!(
        run(&mut r, "unlock base:research_nothing").unwrap_err(),
        "未知研究项"
    );
    assert!(research_need("base:research_ritual_basic").is_some());
}

#[test]
fn save_round_trip_keeps_samples_and_unlocks() {
    let mut r = TeamResearch::default();
    run(&mut r, "register base:iron_ingot rigid 4 flow 4").unwrap();
    run(&mut r, "unlock base:research_essence_basic").unwrap();
    let bytes = r.save();
    let back = r.restore(r.version(), &bytes).unwrap();
    assert_eq!(back, r);
    assert!(r.restore(r.version(), &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(r.restore(r.version(), &extra).is_err());
}

#[test]
fn gates_only_name_researches_that_have_a_need() {
    for (research, objects) in mw_mod_magic::UNLOCKS {
        assert!(research_need(research).is_some(), "{research} 没有需求谱");
        assert!(!objects.is_empty());
    }
    // 需求表里的研究项都不重复。
    let mut ids: Vec<_> = mw_mod_magic::RESEARCH_NEEDS
        .iter()
        .map(|(r, _)| *r)
        .collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n);
}

#[test]
fn locked_objects_open_after_their_research() {
    let mut r = TeamResearch::default();
    // 熬釜归“仪式基础”研究：需 heat 10、rigid 10、flow 10。
    assert_eq!(
        r.locked_for("base:brew_cauldron"),
        ["base:research_ritual_basic"]
    );
    // 不在表里的对象不受限制。
    assert!(r.locked_for("base:iron_ingot").is_empty());
    run(&mut r, "register base:a heat 10 rigid 10 flow 10").unwrap();
    run(&mut r, "unlock base:research_ritual_basic").unwrap();
    assert!(r.locked_for("base:brew_cauldron").is_empty());
}

#[test]
fn place_gate_blocks_until_researched() {
    use mw_runtime::action::PlaceGate;
    let mut r = TeamResearch::default();
    assert_eq!(
        r.blocked(1, "base:brew_cauldron"),
        Some("需要先完成研究：仪式基础")
    );
    assert_eq!(
        r.blocked(1, "brew_cauldron"),
        r.blocked(2, "base:brew_cauldron")
    );
    assert_eq!(r.blocked(1, "base:stone"), None);
    run(&mut r, "register base:a heat 10 rigid 10 flow 10").unwrap();
    run(&mut r, "unlock base:research_ritual_basic").unwrap();
    assert_eq!(r.blocked(1, "base:brew_cauldron"), None);
    // 解锁表里每个研究项都有专门的提示语。
    let fresh = TeamResearch::default();
    for (_, objects) in mw_mod_magic::UNLOCKS {
        for object in *objects {
            assert_ne!(fresh.blocked(1, object), Some("需要先完成研究"), "{object}");
        }
    }
}
