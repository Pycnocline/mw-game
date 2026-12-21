//! 面件后期内容组玩法验收：读分片，驱动 `logistics_machine_covers_later`。
//! 期望值由 Issue 说明列独立推导：白名单 9 项、份数 1 至 16、定量最多 4,000 毫升每 1,000 毫秒、
//! 标签卡最多 9 个类别。

use mw_logistics::logistics_machine_covers_later::*;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::Stack;
use std::collections::BTreeSet;

fn data_path(name: &str) -> String {
    format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn entry_line(text: &str, id: &str) -> String {
    text.lines()
        .find(|l| l.contains(&format!("\"id\": \"{id}\"")))
        .unwrap()
        .to_owned()
}

fn none(_: u32) -> ItemFacts<'static> {
    ItemFacts::default()
}

#[test]
fn shard_ids_equal_plan() {
    let text = std::fs::read_to_string(data_path(
        "shards/logistics-machine-covers-later/shard.json",
    ))
    .unwrap();
    let plan = std::fs::read_to_string(data_path("shard-plan.json")).unwrap();
    assert_eq!(
        shard_ids(&text),
        plan_ids(&plan, "logistics-machine-covers-later")
    );
    assert_eq!(shard_ids(&text).len(), 9);
    assert!(entry_line(&text, "base:inline_filter").contains("\"whitelist_max\": 9"));
    assert!(entry_line(&text, "base:inline_splitter").contains("\"share_max\": 16"));
    let meter = entry_line(&text, "base:cover_fluid_meter");
    assert!(meter.contains(&format!("\"max_ml_per_action\": {FLUID_METER_MAX_ML}")));
    assert!(meter.contains(&format!("\"interval_ms\": {FLUID_METER_INTERVAL_MS}")));
    assert!(entry_line(&text, "base:filter_card_tag")
        .contains(&format!("\"categories_max\": {TAG_CARD_MAX}")));
    assert_eq!((FLUID_METER_MAX_ML, FLUID_METER_INTERVAL_MS), (4000, 1000));
    assert_eq!((INLINE_WHITELIST_MAX, SHARE_RANGE), (9, (1, 16)));
}

#[test]
fn filter_whitelist_holds_nine_and_moves_only_listed() {
    let mut f = InlineFilter::default();
    for i in 1..=9 {
        assert!(f.allow(i));
    }
    assert!(f.allow(9));
    assert!(!f.allow(10));
    assert!(f.passes(3, ItemFacts::default()));
    assert!(!f.passes(10, ItemFacts::default()));

    let mut f = InlineFilter::default();
    f.allow(2);
    let mut src = Chest::new(4, 64);
    src.give(Stack { item: 1, count: 5 });
    src.give(Stack { item: 2, count: 7 });
    let mut dst = Chest::new(1, 4);
    // 目的地只有 4 件空位：多出的 3 件退回来源，不丢。
    assert_eq!(f.transfer(&mut src, &mut dst, 64, &none), 4);
    assert_eq!(src.count_of(2), 3);
    assert_eq!(src.count_of(1), 5);
    assert_eq!(dst.count_of(2), 4);
}

#[test]
fn cards_gate_the_filter() {
    let mut f = InlineFilter::default();
    let mut tag = TagCard::new(ListMode::Allow);
    tag.add(7);
    f.tag_card = Some(tag);
    let ore = ItemFacts {
        categories: &[7, 8],
        durability: None,
    };
    assert!(f.passes(1, ore));
    assert!(!f.passes(1, ItemFacts::default()));
    f.wear_card = Some(WearCard {
        bands: vec![WearBand::Intact],
    });
    assert!(!f.passes(1, ore));
    let worn = ItemFacts {
        categories: &[7],
        durability: Some((100, 100)),
    };
    assert!(f.passes(1, worn));
}

#[test]
fn tag_card_limits_and_modes() {
    let mut c = TagCard::new(ListMode::Deny);
    for i in 0..9 {
        assert!(c.add(i));
    }
    assert!(!c.add(9));
    assert!(c.add(3));
    assert_eq!(c.categories().len(), 9);
    assert!(!c.passes(&[4, 99]));
    assert!(c.passes(&[99]));
    assert!(TagCard::new(ListMode::Deny).passes(&[1]));
    assert!(!TagCard::new(ListMode::Allow).passes(&[1]));
}

#[test]
fn wear_bands() {
    assert!(WearBand::Intact.contains(50, 50));
    assert!(!WearBand::Intact.contains(49, 50));
    assert!(WearBand::UnderQuarter.contains(24, 100));
    assert!(!WearBand::UnderQuarter.contains(25, 100));
    assert!(WearBand::UnderHalf.contains(49, 100));
    assert!(!WearBand::UnderHalf.contains(50, 100));
    assert!(!WearBand::Intact.contains(0, 0));
    let only_worn = WearCard {
        bands: vec![WearBand::UnderHalf],
    };
    assert!(only_worn.passes(10, 100));
    assert!(!only_worn.passes(100, 100));
}

#[test]
fn regulator_passes_set_counts() {
    let mut r = InlineRegulator::default();
    assert!(!r.set_count(1, 0));
    assert!(r.set_count(1, 3));
    let mut src = Chest::new(2, 64);
    src.give(Stack { item: 1, count: 10 });
    let mut dst = Chest::new(2, 64);
    assert_eq!(r.pass(&mut src, &mut dst, &none), 3);
    assert_eq!(r.pass(&mut src, &mut dst, &none), 3);
    assert_eq!(src.count_of(1), 4);
    assert_eq!(dst.count_of(1), 6);
    // 没设件数的物品只受过滤限制。
    src.give(Stack { item: 2, count: 5 });
    let mut r2 = InlineRegulator::default();
    r2.filter.allow(2);
    assert_eq!(r2.pass(&mut src, &mut dst, &none), 5);
}

#[test]
fn splitter_round_robin_with_shares() {
    assert!(InlineSplitter::new(vec![]).is_none());
    assert!(InlineSplitter::new(vec![0]).is_none());
    assert!(InlineSplitter::new(vec![17]).is_none());
    let mut s = InlineSplitter::new(vec![2, 3]).unwrap();
    let (mut a, mut b) = (Chest::new(4, 64), Chest::new(4, 64));
    let stack = Stack { item: 1, count: 10 };
    assert_eq!(s.distribute(stack, &mut [&mut a, &mut b]), 10);
    // 2、3 轮流：2+3+2+3 = 10，a 得 4，b 得 6。
    assert_eq!((a.count_of(1), b.count_of(1)), (4, 6));
    // 再来 1 件，轮到 a。
    assert_eq!(s.current(), 0);
}

#[test]
fn splitter_skips_a_full_exit() {
    let mut s = InlineSplitter::new(vec![4, 4]).unwrap();
    let mut full = Chest::new(1, 1);
    full.give(Stack { item: 9, count: 1 });
    let mut open = Chest::new(2, 64);
    assert_eq!(
        s.distribute(Stack { item: 1, count: 6 }, &mut [&mut full, &mut open]),
        6
    );
    assert_eq!(open.count_of(1), 6);
    // 全满时一件也不出，货留在调用方手里。
    let mut f2 = Chest::new(1, 1);
    f2.give(Stack { item: 9, count: 1 });
    let mut f3 = Chest::new(1, 1);
    f3.give(Stack { item: 9, count: 1 });
    assert_eq!(
        s.distribute(Stack { item: 1, count: 6 }, &mut [&mut f2, &mut f3]),
        0
    );
}

#[test]
fn recipe_filter_reasons() {
    assert_eq!(recipe_filter(1, &[1, 2]), Ok(()));
    assert_eq!(recipe_filter(3, &[1, 2]), Err(RecipeBlock::NotNeeded));
    assert_eq!(recipe_filter(1, &[]), Err(RecipeBlock::NoRecipe));
}

fn tank(fluid: u32, ml: u32, cap: u32) -> Tank {
    let mut t = Tank::new(cap);
    t.fill(fluid, ml).unwrap();
    t
}

#[test]
fn fluid_meter_exact_moves_on_the_second() {
    let mut m = FluidMeter::new(FluidMode::Exact(2500));
    let mut src = tank(1, 10_000, 20_000);
    let mut dst = Tank::new(20_000);
    assert_eq!(m.run(999, &mut src, &mut dst), 0);
    assert_eq!(m.run(1000, &mut src, &mut dst), 2500);
    // 分几次推进与一次推进结果相同：到 4000 毫秒共 4 次。
    assert_eq!(m.run(2500, &mut src, &mut dst), 2500);
    assert_eq!(m.run(4000, &mut src, &mut dst), 5000);
    assert_eq!(src.amount(), 0);
    assert_eq!(dst.amount(), 10_000);
    assert_eq!(m.run(5000, &mut src, &mut dst), 0);
}

#[test]
fn fluid_meter_caps_and_modes() {
    let mode = FluidMode::TopUp(9_000);
    assert_eq!(mode.plan(20_000, 0, 20_000), 4_000);
    assert_eq!(mode.plan(20_000, 8_500, 20_000), 500);
    assert_eq!(FluidMode::Exact(3_000).plan(2_999, 0, 9_999), 0);
    assert_eq!(FluidMode::Exact(3_000).plan(5_000, 0, 2_999), 0);
    assert_eq!(FluidMode::Keep(1_000).plan(1_800, 0, 9_999), 800);
    assert_eq!(FluidMode::Keep(1_000).plan(900, 0, 9_999), 0);
    // 不同液体不混。
    let mut m = FluidMeter::new(FluidMode::TopUp(1000));
    let mut src = tank(1, 1000, 5000);
    let mut dst = tank(2, 100, 5000);
    assert_eq!(m.run(1000, &mut src, &mut dst), 0);
    assert_eq!(src.amount(), 1000);
}

#[test]
fn readout_and_switch() {
    assert_eq!(readout(0, 0).percent, 0);
    assert_eq!(readout(1, 3).percent, 33);
    assert_eq!(
        readout(500, 500),
        Readout {
            value: 500,
            percent: 100
        }
    );
    let s = SwitchCover { threshold: 5 };
    assert!(!s.running(4));
    assert!(s.running(5));
    assert_eq!(s.progress(5, 100, 50), 150);
    assert_eq!(s.progress(4, 100, 50), 100);
}
