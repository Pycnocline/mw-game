use mw_controller::{Controller, Store};
use mw_filter::{Card, Cond, Join, Mode, Rule};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_program::{parse_sentence, Names};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 物品编号：0 铁矿，1 铁锭，2 石头。
const ITEMS: [&str; 3] = ["铁矿", "铁锭", "石头"];

struct Table;
impl Names for Table {
    fn name(&self, key: &str) -> Option<&str> {
        ITEMS.iter().copied().find(|i| *i == key)
    }
    fn key(&self, word: &str) -> Option<&str> {
        ITEMS.iter().copied().find(|i| *i == word)
    }
}

fn select(rule: &Rule) -> Vec<u32> {
    let hit = |i: usize| match &rule.cards[0] {
        Card {
            cond: Cond::Item(k),
            ..
        } => ITEMS[i] == k,
        _ => false,
    };
    assert_eq!((rule.mode, rule.join), (Mode::White, Join::All));
    (0..3).filter(|&i| hit(i)).map(|i| i as u32).collect()
}

struct World {
    stores: BTreeMap<BlockPos, Store>,
}

impl World {
    fn count(&self, x: i32, item: u32) -> u32 {
        let store = &self.stores[&BlockPos::new(x, 0, 0)];
        store.read().unwrap().held(item).unwrap()
    }
}

fn chest(slots: usize, items: &[(u32, u32)]) -> Store {
    let mut chest = Chest::new(slots, 64);
    for &(item, count) in items {
        assert_eq!(chest.give(Stack { item, count }), count);
    }
    Arc::new(RwLock::new(chest))
}

/// 三个箱子：0 原料，1 熔炉料仓，2 仓库。
fn setup(source: &str, stores: [Store; 3]) -> (Controller, World) {
    let mut c = Controller::default();
    let program = parse_sentence(source, &Table).unwrap().program;
    c.set_program(program, select).unwrap();
    let mut world = World {
        stores: BTreeMap::new(),
    };
    for (i, (name, store)) in ["原料", "料仓", "仓库"].into_iter().zip(stores).enumerate() {
        let pos = BlockPos::new(i as i32, 0, 0);
        assert!(c.set_label(pos, Some(name.into())));
        world.stores.insert(pos, store);
    }
    (c, world)
}

fn advance(c: &mut Controller, w: &World, ms: u32) {
    let mut budget = 10_000;
    c.advance(ms, &mut |p| w.stores.get(&p).cloned(), &mut budget);
}

const FEED: &str = "每 2 秒\n从 原料 到 料仓 只要 铁矿 每次 10 留 5\n结束";

#[test]
fn moves_on_time_with_batch_and_keep() {
    let (mut c, w) = setup(
        FEED,
        [chest(9, &[(0, 27), (2, 8)]), chest(9, &[]), chest(9, &[])],
    );
    advance(&mut c, &w, 1999);
    assert_eq!(w.count(1, 0), 0);
    advance(&mut c, &w, 1);
    assert_eq!((w.count(0, 0), w.count(1, 0)), (17, 10));
    advance(&mut c, &w, 60_000);
    assert_eq!((w.count(0, 0), w.count(1, 0)), (5, 22));
    assert_eq!(w.count(0, 2), 8);
}

#[test]
fn stepping_in_small_or_large_pieces_gives_the_same_result() {
    let make = || setup(FEED, [chest(9, &[(0, 64)]), chest(9, &[]), chest(9, &[])]);
    let (mut a, wa) = make();
    let (mut b, wb) = make();
    for _ in 0..100 {
        advance(&mut a, &wa, 50);
    }
    advance(&mut b, &wb, 5_000);
    assert_eq!(wa.count(1, 0), wb.count(1, 0));
    assert_eq!(a.save(), b.save());
}

#[test]
fn a_condition_and_a_target_level_stop_the_feed() {
    let source = "每 1 秒\n如果 仓库 里 铁锭 少于 4\n从 原料 到 料仓 只要 铁矿 补到 6\n结束\n结束";
    let (mut c, w) = setup(source, [chest(9, &[(0, 64)]), chest(9, &[]), chest(9, &[])]);
    advance(&mut c, &w, 3_000);
    assert_eq!(w.count(1, 0), 6);
    let full = &w.stores[&BlockPos::new(2, 0, 0)];
    full.write().unwrap().give(Stack { item: 1, count: 4 });
    w.stores[&BlockPos::new(1, 0, 0)]
        .write()
        .unwrap()
        .take(6, &|_| true);
    advance(&mut c, &w, 3_000);
    assert_eq!(w.count(1, 0), 0);
}

#[test]
fn what_does_not_fit_goes_back_so_nothing_is_lost() {
    let source = "每 1 秒\n从 原料 到 料仓\n结束";
    let (mut c, w) = setup(
        source,
        [chest(9, &[(0, 100), (1, 30)]), chest(1, &[]), chest(1, &[])],
    );
    advance(&mut c, &w, 1_000);
    assert_eq!((w.count(1, 0), w.count(0, 0), w.count(0, 1)), (64, 36, 30));
    assert!(c.held().is_empty());
}

#[test]
fn saving_and_loading_keeps_names_program_and_timing() {
    let (mut c, w) = setup(FEED, [chest(9, &[(0, 27)]), chest(9, &[]), chest(9, &[])]);
    advance(&mut c, &w, 1_500);
    let mut back = Controller::load(&c.save(), select).unwrap();
    assert_eq!(back.save(), c.save());
    advance(&mut back, &w, 500);
    assert_eq!(w.count(1, 0), 10);
    assert!(Controller::load(&c.save()[1..], select).is_err());
}
