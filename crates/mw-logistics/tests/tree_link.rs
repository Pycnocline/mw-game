//! Running a branching run (design: networks-from-blocks, step 6.2). Expected values are worked
//! out by hand from the segment times and the rotation rule, not read back from the code.

mod fixtures;

use mw_logistics::client::Shared;
use mw_logistics::conduit::ConduitBlocks;
use mw_logistics::net::BlockKinds;
use mw_logistics::net_tree::{scan_tree, Tree};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::tag::TagMap;
use mw_logistics::tree_link::TreeLink;
use mw_logistics::Stack;
use mw_power::PowerClient;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

struct Grid(HashMap<BlockPos, BlockId>);
impl BlockAccess for Grid {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.0.get(&p).copied()
    }
}

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(x, 0, z)
}

/// 箱子 (0,0) → 管 (1,0) t0、(2,0) t3 → 岔口 (3,0) → 出口 A：(3,1) 通到 (3,2)；出口 B：(4,0) 通到 (5,0)。
fn tee() -> Tree {
    let reg = fixtures::registry();
    let id = |n: &str| reg.lookup(&format!("base:{n}")).unwrap();
    let g = Grid(
        [
            (at(0, 0), "chest"),
            (at(1, 0), "pipe_t0"),
            (at(2, 0), "pipe_t3"),
            (at(3, 0), "pipe_t1"),
            (at(3, 1), "pipe_t0"),
            (at(3, 2), "chest"),
            (at(4, 0), "pipe_t0"),
            (at(5, 0), "chest"),
        ]
        .into_iter()
        .map(|(p, n)| (p, id(n)))
        .collect(),
    );
    let endpoints = [id("chest")];
    let ends = BlockKinds {
        world: &g,
        endpoints: &endpoints,
        containers: &endpoints,
    };
    let blocks = ConduitBlocks::from_registry(&reg);
    scan_tree(&g, &blocks, &TagMap::default(), &ends, at(1, 0)).unwrap()
}

fn chest(slots: usize) -> Shared<Chest> {
    Arc::new(RwLock::new(Chest::new(slots, 64)))
}

struct Run {
    link: TreeLink,
    src: Shared<Chest>,
    a: Shared<Chest>,
    b: Shared<Chest>,
}

fn run(items: u32, b_slots: usize) -> Run {
    let tree = tee();
    assert_eq!(TreeLink::target_cells(&tree), vec![at(3, 2), at(5, 0)]);
    let (src, a, b) = (chest(1), chest(4), chest(b_slots));
    src.write().unwrap().give(Stack {
        item: 1,
        count: items,
    });
    let link = TreeLink::new(&tree, src.clone(), vec![a.clone(), b.clone()]).unwrap();
    Run { link, src, a, b }
}

fn count(c: &Shared<Chest>, item: u32) -> u32 {
    c.read().unwrap().count_of(item)
}

#[test]
fn packets_alternate_between_the_exits() {
    // 20 件按每包 4 件分五包；两个出口都空闲，按出口顺序轮流：A、B、A、B、A。
    let mut r = run(20, 4);
    r.link.deliver(60_000);
    assert_eq!((count(&r.a, 1), count(&r.b, 1)), (12, 8));
    assert_eq!(r.link.in_transit(), 0);
    assert_eq!(count(&r.src, 1), 0);
}

#[test]
fn a_blocked_exit_stops_taking_packets_and_nothing_is_lost() {
    // B 只有一格且已被别的物品占满：第二个包（轮到 B）走进 B 线后卡在末段；
    // 此后 B 线入口被占，其余包全部改走 A。20 件 = A 收 16 + B 线里卡着 4。
    let mut r = run(20, 1);
    r.b.write().unwrap().give(Stack { item: 9, count: 64 });
    r.link.deliver(60_000);
    assert_eq!((count(&r.a, 1), count(&r.b, 1)), (16, 0));
    assert_eq!(r.link.in_transit(), 4, "卡在 B 线里，没有丢");
    assert_eq!(count(&r.src, 1), 0);
    assert_eq!(count(&r.b, 9), 64);
}

#[test]
fn a_sorter_list_decides_the_exit() {
    // 出口 0 名单为 {2}，出口 1 无名单：物品 2 去出口 0，物品 1 只能去无名单的出口 1。
    let mut r = run(0, 4);
    assert!(r.link.set_list(at(3, 0), 0, vec![2]));
    assert!(!r.link.set_list(at(3, 0), 5, vec![2]));
    assert!(!r.link.set_list(at(9, 9), 0, vec![2]));
    let mut s = r.src.write().unwrap();
    s.set_slot(0, Some(Stack { item: 2, count: 4 }));
    drop(s);
    r.link.deliver(30_000);
    assert_eq!((count(&r.a, 2), count(&r.b, 2)), (4, 0));
    r.src.write().unwrap().give(Stack { item: 1, count: 8 });
    r.link.deliver(90_000);
    assert_eq!((count(&r.a, 1), count(&r.b, 1)), (0, 8));
}

#[test]
fn slicing_time_differently_gives_the_same_result() {
    let mut once = run(40, 4);
    let mut fine = run(40, 4);
    once.link.deliver(37_000);
    for t in (100..=37_000).step_by(100) {
        fine.link.deliver(t);
    }
    assert_eq!(once.link.capture(), fine.link.capture());
    assert_eq!(count(&once.a, 1), count(&fine.a, 1));
    assert_eq!(count(&once.b, 1), count(&fine.b, 1));
    let mut by_events = run(40, 4);
    let mut now = 0;
    by_events.link.deliver(0);
    while let Some(t) = by_events.link.next_event_ms(now).filter(|&t| t <= 37_000) {
        by_events.link.step(t, &[]);
        now = t;
    }
    by_events.link.deliver(37_000);
    assert_eq!(once.link.capture(), by_events.link.capture());
}

#[test]
fn capture_and_restore_continue_identically() {
    let mut a = run(40, 4);
    a.link.deliver(9_000);
    let state = a.link.capture();
    let mut b = run(0, 4);
    b.src
        .write()
        .unwrap()
        .set_slot(0, a.src.read().unwrap().slots()[0]);
    *b.a.write().unwrap() = a.a.read().unwrap().clone();
    *b.b.write().unwrap() = a.b.read().unwrap().clone();
    b.link.restore(state).unwrap();
    a.link.deliver(50_000);
    b.link.deliver(50_000);
    assert_eq!(a.link.capture(), b.link.capture());
    assert_eq!(
        (count(&a.a, 1), count(&a.b, 1)),
        (count(&b.a, 1), count(&b.b, 1))
    );
    assert_eq!(count(&a.a, 1) + count(&a.b, 1), 40);
}

#[test]
fn draining_returns_every_item_in_the_run() {
    let mut r = run(20, 4);
    r.link.deliver(3_500);
    let out: u32 = r.link.drain().iter().map(|s| s.count).sum();
    let got = count(&r.a, 1) + count(&r.b, 1) + count(&r.src, 1);
    assert_eq!(out + got, 20);
    assert_eq!(r.link.in_transit(), 0);
}
