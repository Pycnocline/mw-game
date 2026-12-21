//! 恒星外观预设玩法验收：读分片，驱动核心与熔炉，检查各预设按说明列的事件解锁。
//! 期望值按登记册说明列手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_endgame::endgame_cls_preset_later::*;
use mw_endgame::star_core::{Core, Perks};
use mw_endgame::star_forge::{Bay, Forge, Recipe};
use serde_json::json;

const GROUP: &str = "endgame-cls-preset-later";

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/endgame-cls-preset-later/shard.json"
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
    assert_eq!(s.entries.len(), 8);
    for (look, e) in Look::ALL.iter().zip(&s.entries) {
        assert_eq!(look.item_id(), e.id);
        assert_eq!(e.kind, "data");
        assert_eq!(e.fields["cosmetic_only"], json!(true));
        assert_eq!(e.fields["affects_numbers"], json!(false));
    }
}

#[test]
fn unlock_data_matches_register_text() {
    let s = shard();
    assert_eq!(
        entry(&s, "base:star_forge_look_default").fields["unlock"],
        json!(null)
    );
    let azure = &entry(&s, "base:star_forge_look_azure").fields["unlock"];
    assert_eq!(azure, &json!({"event": "burn_level_reached", "value": 3}));
    let violet = &entry(&s, "base:star_forge_look_violet").fields["unlock"];
    assert_eq!(violet, &json!({"event": "star_points_total", "value": 10}));
    assert_eq!(AZURE_LEVEL, 3);
    assert_eq!(VIOLET_POINTS, 10);
}

#[test]
fn default_is_available_and_ember_unlocks_on_first_ignition() {
    let perks = Perks::default();
    let mut t = Tracker::default();
    let mut core = Core::new();
    t.observe_core(&core, &perks);
    assert_eq!(t.unlocked_looks(), vec![Look::Default]);
    core.feed(100);
    core.ignite(1, &perks).unwrap();
    t.observe_core(&core, &perks);
    assert_eq!(t.unlocked_looks(), vec![Look::Default, Look::Ember]);
}

#[test]
fn azure_unlocks_when_burn_level_first_reaches_three() {
    let perks = Perks::default();
    let (mut t, mut core) = (Tracker::default(), Core::new());
    core.feed(200);
    core.ignite(2, &perks).unwrap();
    t.observe_core(&core, &perks);
    assert!(!t.unlocked(Look::Azure));
    assert!(core.set_level(3));
    t.observe_core(&core, &perks);
    assert!(t.unlocked(Look::Azure));
    // 降回 2 档，解锁保持。
    core.set_level(2);
    t.observe_core(&core, &perks);
    assert!(t.unlocked(Look::Azure));
}

#[test]
fn violet_needs_ten_star_points_in_total() {
    let perks = Perks::default();
    let (mut t, mut core) = (Tracker::default(), Core::new());
    // 燃烧档 5 每分钟 250 份；点火 100 加 10,000 份。每 1,000 份得 1 点。
    core.feed(10_100);
    core.ignite(5, &perks).unwrap();
    // 烧 9,000 份 = 36 分钟 = 2,160,000 毫秒：9 点，未解锁。
    core.burn(2_160_000, &perks);
    t.observe_core(&core, &perks);
    assert_eq!(core.points_earned(&perks), 9);
    assert!(!t.unlocked(Look::Violet));
    // 再烧 1,000 份 = 4 分钟 = 240,000 毫秒：10 点，解锁。
    core.burn(240_000, &perks);
    t.observe_core(&core, &perks);
    assert!(t.unlocked(Look::Violet));
}

#[test]
fn mono_unlocks_after_the_core_goes_out_once() {
    let perks = Perks::default();
    let (mut t, mut core) = (Tracker::default(), Core::new());
    core.feed(105);
    core.ignite(5, &perks).unwrap();
    t.observe_core(&core, &perks);
    assert!(!t.unlocked(Look::Mono));
    // 只剩 5 份燃料，档 5 每分钟 250 份：不到 2 秒耗尽熄火。
    core.burn(10_000, &perks);
    assert!(!core.lit());
    t.observe_core(&core, &perks);
    assert!(t.unlocked(Look::Mono));
    // 熄着期间重复观察不重复计数，也不撤销。
    t.observe_core(&core, &perks);
    assert_eq!(t.save().shutdowns, 1);
}

#[test]
fn rainbow_and_verdant_follow_batches_and_dusk_follows_rings() {
    let perks = Perks::default();
    let mut t = Tracker::default();
    // 熔炼舱：燃烧档 1 核温 7,000 度，1 批 30 秒。
    let mut f = Forge::new(&[Bay::Smelt, Bay::Plasma]);
    assert!(f.order(
        0,
        1,
        Recipe {
            temp: 7_000,
            time_ms: 30_000
        }
    ));
    f.core.feed(300);
    f.core.ignite(3, &perks).unwrap();
    assert!(f.order(
        1,
        1,
        Recipe {
            temp: 11_000,
            time_ms: 30_000
        }
    ));
    f.advance(20_000);
    t.observe_forge(&f);
    assert!(!t.unlocked(Look::Rainbow) && !t.unlocked(Look::Verdant));
    f.advance(10_000);
    t.observe_forge(&f);
    assert!(t.unlocked(Look::Rainbow) && t.unlocked(Look::Verdant));
    // 三环全部建成才解锁暮光；环数只增不减。
    t.set_rings_built(2);
    assert!(!t.unlocked(Look::Dusk));
    t.set_rings_built(3);
    t.set_rings_built(1);
    assert!(t.unlocked(Look::Dusk));
}

#[test]
fn console_only_selects_unlocked_looks_and_save_keeps_unlocks() {
    let perks = Perks::default();
    let (mut t, mut core) = (Tracker::default(), Core::new());
    let mut c = Console::default();
    assert_eq!(c.current(), Look::Default);
    assert_eq!(c.select(Look::Ember, &t), Err(Locked(Look::Ember)));
    assert_eq!(c.current(), Look::Default);
    core.feed(100);
    core.ignite(1, &perks).unwrap();
    t.observe_core(&core, &perks);
    c.select(Look::Ember, &t).unwrap();
    assert_eq!(c.current(), Look::Ember);
    // 读档后解锁保留。
    let mut t2 = Tracker::default();
    t2.load(t.save());
    assert!(t2.unlocked(Look::Ember));
}
