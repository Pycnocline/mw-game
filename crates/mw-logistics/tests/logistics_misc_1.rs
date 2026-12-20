//! 物流零散条目 1 内容组玩法验收：读分片，驱动 `logistics_misc_1`。
//! 期望值按 Issue 说明列手工推导：接驳格 6 片、每 500 毫秒 4 件或 500 毫升、
//! 过滤卡 9 项、同频箱 18 格、调度台每秒 128 件或 16,000 毫升、单品库 32,000 件每级乘 4。

use mw_logistics::logistics_misc_1::*;
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::{Blocked, Stack};
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    let p = format!("{}/../mw-content/data/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p).unwrap()
}

/// 不引入 JSON 依赖：分片里每个条目标识都写成 `"id": "..."`。
fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

/// 预期清单里 `"<组>": [ ... ]` 数组内的全部字符串。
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

/// 取某条目到下一个条目之间的文本，用于核对字段。
fn entry_text(text: &str, id: &str) -> String {
    let rest = &text[text.find(&format!("\"id\": \"{id}\"")).unwrap()..];
    let end = rest[1..].find("\"id\": ").map_or(rest.len(), |n| n + 1);
    rest[..end].to_owned()
}

#[test]
fn shard_ids_equal_plan() {
    let shard = shard_ids(&data("shards/logistics-misc-1/shard.json"));
    let plan = plan_ids(&data("shard-plan.json"), "logistics-misc-1");
    assert_eq!(shard, plan);
    assert_eq!(shard.len(), 44);
    assert!(std::path::Path::new(&format!(
        "{}/../mw-content/data/shards/logistics-misc-1/README.md",
        env!("CARGO_MANIFEST_DIR")
    ))
    .is_file());
}

#[test]
fn shard_records_description_numbers() {
    let t = data("shards/logistics-misc-1/shard.json");
    assert!(entry_text(&t, "base:link_tab_item").contains("\"max_per_cell\": 6"));
    assert!(entry_text(&t, "base:mass_vault_t3").contains("\"capacity_items\": 2048000"));
    assert!(entry_text(&t, "base:mass_tank_t7").contains("\"capacity_ml\": 4194304000"));
    assert!(entry_text(&t, "base:vault_upgrade_t6").contains("\"to_tier\": 7"));
    assert!(entry_text(&t, "base:dispatch_line").contains("\"max_cells\": 64"));
}

fn stocked(item: u32, count: u32) -> Chest {
    let mut c = Chest::new(4, 64);
    c.give(Stack { item, count });
    c
}

#[test]
fn a_cell_takes_six_tabs_and_each_moves_four_per_half_second() {
    let mut cell = LinkCell::default();
    for _ in 0..6 {
        assert!(cell.add_tab(0, None));
    }
    assert!(!cell.add_tab(0, None), "seventh tab refused");
    assert_eq!(cell.tabs(), 6);
    let (mut a, mut b) = (stocked(1, 60), Chest::new(4, 64));
    assert_eq!(cell.advance(499, &mut a, &mut b), 0);
    assert_eq!(cell.advance(500, &mut a, &mut b), 24);
    assert_eq!(b.total(), 24);
}

#[test]
fn one_tab_slicing_time_gives_the_same_result() {
    let run = |dt: u64| {
        let mut cell = LinkCell::default();
        cell.add_tab(0, None);
        let (mut a, mut b) = (stocked(1, 40), Chest::new(4, 64));
        let mut t = 0;
        while t < 2_000 {
            t += dt;
            cell.advance(t, &mut a, &mut b);
        }
        (a.total(), b.total())
    };
    assert_eq!(run(1), run(2_000));
    assert_eq!(run(1), (24, 16));
}

#[test]
fn refused_items_go_back_to_the_source() {
    let mut cell = LinkCell::default();
    cell.add_tab(0, None);
    let (mut a, mut b) = (stocked(1, 10), Chest::new(1, 2));
    assert_eq!(cell.advance(500, &mut a, &mut b), 2);
    assert_eq!((a.total(), b.total()), (8, 2));
}

#[test]
fn filter_card_lists_nine_in_either_mode() {
    let mut w = FilterCard::new(CardMode::Whitelist);
    let mut b = FilterCard::new(CardMode::Blacklist);
    assert!(!w.passes(1) && b.passes(1), "empty lists");
    for i in 1..=9 {
        w.add(i).unwrap();
        b.add(i).unwrap();
    }
    assert_eq!(w.add(10), Err(CardFull));
    assert_eq!(b.add(9), Ok(()));
    assert!(w.passes(9) && !w.passes(10));
    assert!(!b.passes(9) && b.passes(10));
}

#[test]
fn a_card_in_a_tab_moves_only_what_it_passes() {
    let mut card = FilterCard::new(CardMode::Whitelist);
    card.add(2).unwrap();
    let mut cell = LinkCell::default();
    cell.add_tab(0, Some(card));
    let mut a = Chest::new(4, 64);
    a.give(Stack { item: 1, count: 8 });
    a.give(Stack { item: 2, count: 8 });
    let mut b = Chest::new(4, 64);
    assert_eq!(cell.advance(500, &mut a, &mut b), 4);
    assert_eq!((b.count_of(2), b.count_of(1)), (4, 0));
}

#[test]
fn fluid_tab_moves_500_ml_at_a_time() {
    let (mut a, mut b) = (Tank::new(5_000), Tank::new(5_000));
    a.fill(3, 1_200).unwrap();
    assert_eq!(fluid_tab_move(&mut a, &mut b), Ok(500));
    assert_eq!(fluid_tab_move(&mut a, &mut b), Ok(500));
    assert_eq!(fluid_tab_move(&mut a, &mut b), Ok(200));
    assert_eq!(fluid_tab_move(&mut a, &mut b), Err(Blocked::SourceEmpty));
    assert_eq!(b.contents(), Some((3, 1_200)));
    let mut c = Tank::new(5_000);
    c.fill(4, 100).unwrap();
    assert_eq!(fluid_tab_move(&mut c, &mut b), Err(Blocked::FluidMismatch));
    let mut small = Tank::new(300);
    a.fill(3, 400).unwrap();
    assert_eq!(fluid_tab_move(&mut a, &mut small), Ok(300));
    assert_eq!(
        fluid_tab_move(&mut a, &mut small),
        Err(Blocked::ReceiverFull)
    );
    assert_eq!(a.amount(), 100);
}

#[test]
fn frequency_code_shares_one_inventory() {
    let mut s = FreqStore::new(64);
    assert_eq!(s.chest(123).unwrap().slots().len(), 18);
    s.chest(123).unwrap().give(Stack { item: 1, count: 70 });
    assert_eq!(s.chest(123).unwrap().total(), 70);
    assert_eq!(s.chest(124).unwrap().total(), 0);
    assert!(s.chest(1_000).is_none() && s.tank(1_000).is_none());
    assert_eq!(s.tank(5).unwrap().capacity(), 16_000);
    s.tank(5).unwrap().fill(2, 20_000).unwrap();
    assert_eq!(s.tank(5).unwrap().amount(), 16_000);
}

#[test]
fn relay_needs_one_in_each_of_two_zones() {
    let mut r = Relays::default();
    r.place(1);
    assert!(!r.linked(1, 2));
    r.place(2);
    assert!(r.linked(1, 2) && r.linked(2, 1));
    assert!(!r.linked(1, 1));
    r.remove(2);
    assert!(!r.linked(1, 2));
}

#[test]
fn console_budget_is_128_items_or_16000_ml_per_second() {
    let mut b = DispatchBudget::default();
    assert_eq!(b.take_items(0, 100), 100);
    assert_eq!(b.take_items(999, 100), 28);
    assert_eq!(b.take_items(1_000, 100), 100);
    assert_eq!(b.take_fluid(1_500, 20_000), 16_000);
    assert_eq!(b.take_fluid(1_999, 1), 0);
    assert_eq!(b.take_fluid(2_000, 1), 1);
}

#[test]
fn console_has_sixteen_taps_and_lines_stop_at_64() {
    let mut c = Console::default();
    for i in 0..16 {
        assert!(c.add_tap(&format!("tap{i}")));
    }
    assert!(!c.add_tap("tap16"));
    assert!(!c.add_tap("tap0"), "names are unique");
    assert_eq!(c.taps(), 16);
    assert!(line_length_ok(64) && !line_length_ok(65));
}

#[test]
fn mass_capacities_multiply_by_four_each_level() {
    assert_eq!(vault_capacity(0), Some(32_000));
    assert_eq!(vault_capacity(1), Some(128_000));
    assert_eq!(vault_capacity(2), Some(512_000));
    assert_eq!(vault_capacity(7), Some(524_288_000));
    assert_eq!(vault_capacity(8), None);
    assert_eq!(mass_tank_capacity(0), Some(256_000));
    assert_eq!(mass_tank_capacity(3), Some(16_384_000));
    assert_eq!(mass_tank_capacity(7), Some(4_194_304_000));
}

#[test]
fn vault_holds_one_kind_and_upgrades_in_place() {
    let mut v = MassVault::new(0).unwrap();
    assert_eq!(v.give(1, 40_000), 32_000);
    assert_eq!(v.give(2, 5), 0, "second kind refused");
    assert!(!v.upgrade(1), "wrong kit");
    assert!(v.upgrade(0));
    assert_eq!(v.tier(), 1);
    assert_eq!(
        v.held(),
        Some(Stack {
            item: 1,
            count: 32_000
        })
    );
    assert_eq!(v.give(1, 200_000), 96_000);
    assert_eq!(v.take(1_000_000).unwrap().count, 128_000);
    assert_eq!(v.held(), None);
    assert_eq!(v.give(2, 1), 1, "an emptied vault takes a new kind");
    let mut top = MassVault::new(7).unwrap();
    assert!(!top.upgrade(7));
    assert!(MassVault::new(8).is_none());
}

#[test]
fn mass_tank_upgrade_keeps_the_liquid() {
    let mut t = MassTank::new(0).unwrap();
    assert_eq!(t.tank_mut().fill(9, 300_000), Ok(256_000));
    assert!(t.upgrade(0));
    assert_eq!(t.contents(), Some((9, 256_000)));
    assert_eq!(t.tank_mut().fill(9, 1_000_000), Ok(768_000));
    assert!(!t.upgrade(0));
}
