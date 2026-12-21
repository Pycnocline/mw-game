//! 终局任务章玩法验收：读分片，驱动核心、储能塔与 `endgame_cls_quest_later`。
//! 期望值按登记册说明列手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::endgame_cls_quest_later::*;
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::vault_tower::Tower;
use serde_json::json;

const GROUP: &str = "endgame-cls-quest-later";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-quest-later/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(s: &'a Shard, id: &str) -> &'a mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan(GROUP).unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 13);
    assert!(s.entries.iter().all(|e| e.kind == "data" && !e.provisional));
}

#[test]
fn chapter_lists_twelve_quests_in_suggested_order() {
    let s = shard();
    let ch = entry(&s, "base:endgame_quest_chapter");
    assert_eq!(ch.fields["count"], json!(12));
    assert_eq!(ch.fields["order_enforced"], json!(false));
    let order: Vec<&str> = ch.fields["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let code: Vec<&str> = Quest::ORDER.iter().map(|q| q.item_id()).collect();
    assert_eq!(order, code);
    assert_eq!(order[0], "base:endgame_quest_first_sample");
    assert_eq!(order[11], "base:endgame_quest_primal_order");
    for (i, id) in order.iter().enumerate() {
        assert_eq!(entry(&s, id).fields["index"], json!(i + 1));
        assert_eq!(entry(&s, id).fields["consumes_items"], json!(false));
    }
}

#[test]
fn objective_kinds_match_register_text() {
    let s = shard();
    // 说明列：抵达 1、交付 3、放置 2、制作 4、观察 2。
    let want = [
        (Quest::FirstSample, Kind::Arrive, "arrive"),
        (Quest::FirstResolve, Kind::Deliver, "deliver"),
        (Quest::Ignite, Kind::Place, "place"),
        (Quest::FirstHotIngot, Kind::Craft, "craft"),
        (Quest::FirstPlasma, Kind::Craft, "craft"),
        (Quest::FirstCatalyst, Kind::Deliver, "deliver"),
        (Quest::FirstRegen, Kind::Observe, "observe"),
        (Quest::VaultLayers, Kind::Place, "place"),
        (Quest::FirstParticle, Kind::Craft, "craft"),
        (Quest::FirstDenseCore, Kind::Craft, "craft"),
        (Quest::FamilySet, Kind::Observe, "observe"),
        (Quest::PrimalOrder, Kind::Deliver, "deliver"),
    ];
    for (q, k, name) in want {
        assert_eq!(q.kind(), k);
        assert_eq!(entry(&s, q.item_id()).fields["objective"], json!(name));
    }
    assert_eq!(
        entry(&s, "base:endgame_quest_ignite").fields["hold_ms"],
        json!(600_000)
    );
    assert_eq!(
        entry(&s, "base:endgame_quest_vault_layers").fields["layers"],
        json!(4)
    );
}

#[test]
fn ignite_needs_ten_continuous_minutes() {
    let perks = Perks::default();
    // 燃烧档 1 每分钟 10 份：点火费 100，再供 100 份够烧 10 分钟。
    let mut core = Core::new();
    core.feed(200);
    core.ignite(1, &perks).unwrap();
    let mut book = Book::default();
    for minute in 1..=9 {
        core.burn(60_000, &perks);
        assert_eq!(book.observe_core(&core, 60_000), None, "第 {minute} 分钟");
    }
    assert!(!book.done(Quest::Ignite));
    core.burn(60_000, &perks);
    assert_eq!(book.observe_core(&core, 60_000), Some(Quest::Ignite));
    // 再观察不重复完成。
    assert_eq!(book.observe_core(&core, 60_000), None);
}

#[test]
fn going_out_restarts_the_ignite_clock() {
    let perks = Perks::default();
    let mut core = Core::new();
    core.feed(105);
    core.ignite(5, &perks).unwrap();
    let mut book = Book::default();
    assert_eq!(book.observe_core(&core, 300_000), None);
    assert_eq!(book.save().lit_ms, 300_000);
    // 档 5 只剩 5 份燃料，几秒内熄火；熄着时清零。
    core.burn(30_000, &perks);
    assert!(!core.lit());
    assert_eq!(book.observe_core(&core, 30_000), None);
    assert_eq!(book.save().lit_ms, 0);
    // 重新点火后要从头再满 10 分钟。
    core.feed(100);
    core.ignite(1, &perks).unwrap();
    assert_eq!(book.observe_core(&core, 599_999), None);
    assert_eq!(book.observe_core(&core, 1), Some(Quest::Ignite));
}

#[test]
fn vault_quest_needs_four_layers_at_once() {
    let mut book = Book::default();
    let mut t = Tower::new(3, 0);
    assert_eq!(book.observe_tower(&t), None);
    t.add_layer().unwrap();
    assert_eq!(t.layers(), 4);
    assert_eq!(book.observe_tower(&t), Some(Quest::VaultLayers));
    // 拆回三层不撤销。
    t.remove_layer().unwrap();
    assert_eq!(book.observe_tower(&t), None);
    assert!(book.done(Quest::VaultLayers));
}

#[test]
fn events_complete_quests_once_in_any_order() {
    let mut book = Book::default();
    assert_eq!(book.next_suggested(), Some(Quest::FirstSample));
    // 倒序完成：不强制顺序。
    assert_eq!(
        book.on_event(Event::PrimalOrderDelivered),
        Some(Quest::PrimalOrder)
    );
    assert_eq!(book.on_event(Event::PrimalOrderDelivered), None);
    assert_eq!(
        book.on_event(Event::DenseCoreMade),
        Some(Quest::FirstDenseCore)
    );
    assert_eq!(
        book.completed(),
        vec![Quest::FirstDenseCore, Quest::PrimalOrder]
    );
    assert_eq!(book.next_suggested(), Some(Quest::FirstSample));
    assert!(!book.chapter_complete());
}

#[test]
fn full_chapter_and_save_round_trip() {
    let mut book = Book::default();
    let all = [
        Event::SampleCored,
        Event::ResolveTaken,
        Event::HotIngotMade,
        Event::PlasmaMade,
        Event::CatalystBatchDone,
        Event::ResidueRegenerated,
        Event::ParticleMade,
        Event::DenseCoreMade,
        Event::FamilyLit,
        Event::PrimalOrderDelivered,
    ];
    for ev in all {
        assert!(book.on_event(ev).is_some());
    }
    // 事件型 10 项完成，缺点燃与塔两项。
    assert_eq!(book.completed().len(), 10);
    assert!(!book.chapter_complete());
    assert_eq!(book.next_suggested(), Some(Quest::Ignite));
    let mut t = Tower::new(4, 0);
    book.observe_tower(&t);
    t.add_layer().unwrap();
    let perks = Perks::default();
    let mut core = Core::new();
    core.feed(200);
    core.ignite(1, &perks).unwrap();
    book.observe_core(&core, 600_000);
    assert!(book.chapter_complete());
    let mut other = Book::default();
    other.load(book.save());
    assert!(other.chapter_complete());
    assert_eq!(other.next_suggested(), None);
}
