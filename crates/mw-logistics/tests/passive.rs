//! 无泵管网对照。通用线集每次都结算所有端点，作为逐步参照。

use mw_logistics::belt::{Line, LineState, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::{LinkSet, PassiveItems};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_power::PowerClient;
use std::sync::{Arc, RwLock};

fn chest(item: u32, count: u32) -> Shared<Chest> {
    let mut c = Chest::new(2, 8);
    c.give(Stack { item, count });
    Arc::new(RwLock::new(c))
}

fn link(src: &Shared<Chest>, dst: &Shared<Chest>, segments: &[Segment]) -> ItemLink {
    ItemLink {
        line: Line::new(segments.to_vec()),
        pump: None,
        motor: None,
        src: src.clone(),
        dst: dst.clone(),
    }
}

fn states(lines: &[ItemLink]) -> Vec<LineState> {
    lines.iter().map(|l| l.line.capture()).collect()
}

#[test]
fn capture_and_replacement_materialize_progress_without_touching_either_port() {
    let (a, b) = (chest(1, 12), chest(1, 0));
    let pipes = PassiveItems::default();
    let mut driver = pipes.clone();
    pipes.replace(vec![link(&a, &b, &[Segment::FAST, Segment::NORMAL])]);
    driver.step(0, &[]);
    let src = a.write().unwrap();
    let dst = b.write().unwrap();
    for t in [0, 10, 21, 99] {
        driver.deliver(t);
        assert!(driver.requests(t).is_empty());
        assert_eq!(driver.next_event_ms(t), Some(500));
        assert_eq!(pipes.in_transit(), 4);
    }
    let first = &pipes.capture()[0];
    assert_eq!(first.now_ms, 99);
    assert_eq!(first.slots[0].as_ref().unwrap().elapsed, 99);
    driver.deliver(499);
    let old = pipes.replace(vec![]);
    assert_eq!(old[0].line.now_ms(), 499);
    assert_eq!(old[0].line.packets().next().unwrap().permille, 998);
    assert_eq!((src.total(), dst.total()), (8, 0));
    assert_eq!(driver.next_event_ms(499), None);
    assert_eq!(pipes.in_transit(), 0);
    drop((src, dst));
    pipes.replace(old);
    driver.step(500, &[]);
    assert_eq!(pipes.in_transit(), 8);
    assert_eq!(driver.next_event_ms(500), Some(1000));
}

#[test]
fn an_expired_line_beats_a_waiting_line_when_their_shared_destination_reopens() {
    let (a, b, dst) = (chest(1, 4), chest(2, 4), chest(3, 16));
    let mut pipes = PassiveItems::default();
    pipes.replace(vec![
        link(&a, &dst, &[Segment::NORMAL]),
        link(&b, &dst, &[Segment::FAST]),
    ]);
    pipes.deliver(0);
    assert_eq!(pipes.next_event_ms(500), Some(1000));
    pipes.deliver(500);
    assert_eq!(pipes.in_transit(), 8);
    dst.write().unwrap().take_any(8);
    pipes.deliver(1000);
    assert_eq!(dst.read().unwrap().count_of(1), 4);
    assert_eq!(dst.read().unwrap().count_of(2), 0);
    assert_eq!(pipes.in_transit(), 4);
    dst.write().unwrap().take(4, &|i| i == 1);
    // 同刻再次尝试，目标现在能接受第二种物品。
    pipes.step(1000, &[]);
    assert_eq!(dst.read().unwrap().count_of(2), 4);
    assert_eq!(pipes.in_transit(), 0);
    // 同刻补货，空入口也必须立即响应。
    a.write().unwrap().give(Stack { item: 1, count: 2 });
    pipes.deliver(1000);
    assert_eq!(pipes.in_transit(), 2);
    assert_eq!(pipes.next_event_ms(1000), Some(2000));
}

fn fixture() -> (Vec<ItemLink>, [Shared<Chest>; 4]) {
    let a = chest(1, 14);
    let b = chest(2, 0);
    let c = chest(3, 15);
    let d = chest(4, 14);
    let narrow = Segment {
        service_ms: 137,
        packet: 1,
    };
    let mut items = vec![
        link(&a, &b, &[Segment::FAST, narrow, Segment::FAST]),
        link(&a, &c, &[narrow, Segment::NORMAL]),
        link(&d, &b, &[Segment::NORMAL, narrow]),
        link(&b, &c, &[Segment::FAST]),
        link(&c, &a, &[Segment::NORMAL]),
    ];
    items[4].line.whitelist = vec![1, 4];
    (items, [a, b, c, d])
}

#[test]
fn mixed_speeds_partial_acceptance_and_rewiring_match_polling() {
    let (lines, fast) = fixture();
    let (items, slow) = fixture();
    let mut indexed = PassiveItems::default();
    indexed.replace(lines);
    let mut direct = LinkSet {
        items,
        ..Default::default()
    };
    let mut now = 0;
    for n in 0..500 {
        now += [0, 1, 0, 31, 135, 2, 499, 0, 2003][n % 9];
        for stores in [&fast, &slow] {
            if n % 5 == 0 {
                stores[n % 4].write().unwrap().take_any(3);
            }
            if n % 7 == 0 {
                stores[3].write().unwrap().give(Stack { item: 4, count: 4 });
            }
        }
        for client in [&mut indexed as &mut dyn PowerClient, &mut direct] {
            client.deliver(now);
            client.step(now, &[]);
        }
        for (a, b) in fast.iter().zip(&slow) {
            assert_eq!(*a.read().unwrap(), *b.read().unwrap());
        }
        for query in [now, now + 150, now + 600] {
            assert_eq!(indexed.next_event_ms(query), direct.next_event_ms(query));
        }
        if n % 11 == 0 {
            assert_eq!(indexed.capture(), states(&direct.items));
        }
        if n % 29 == 0 {
            let mut old = indexed.replace(vec![]);
            assert_eq!(states(&old), states(&direct.items));
            old.reverse();
            direct.items.reverse();
            indexed.replace(old);
        }
    }
    assert_eq!(indexed.capture(), states(&direct.items));
}

#[test]
fn delayed_endpoint_locks_keep_exact_and_overdue_arrivals() {
    for segments in [vec![Segment::FAST], vec![Segment::NORMAL, Segment::FAST]] {
        let (a, b) = (chest(1, 0), chest(1, 15));
        let mut pipe = link(&a, &b, &segments);
        let mut oracle = Line::new(segments);
        let mut src = a.read().unwrap().clone();
        let mut dst = b.read().unwrap().clone();
        let mut now = 0;
        for (n, dt) in [0, 500, 1, 499, 0, 1500, 0, 3201].into_iter().enumerate() {
            if n == 1 || n == 5 {
                let stack = Stack { item: 1, count: 9 };
                a.write().unwrap().give(stack);
                src.give(stack);
            }
            if n == 4 || n == 6 {
                b.write().unwrap().take_any(7);
                dst.take_any(7);
            }
            now += dt;
            pipe.deliver(now);
            oracle.advance(dt, &mut src, &mut dst);
            assert_eq!(pipe.line.capture(), oracle.capture());
            assert_eq!(*a.read().unwrap(), src);
            assert_eq!(*b.read().unwrap(), dst);
        }
    }
}

#[test]
fn long_idle_interval_keeps_an_empty_and_a_blocked_line_on_the_same_clock() {
    let (empty, full, stock) = (chest(1, 0), chest(2, 16), chest(3, 4));
    let mut pipes = PassiveItems::default();
    pipes.replace(vec![
        link(&empty, &full, &[Segment::NORMAL]),
        link(&stock, &full, &[Segment::FAST]),
    ]);
    let now = u64::from(u32::MAX) + 1_000;
    pipes.deliver(now);
    let saved = pipes.capture();
    assert_eq!(saved[0].now_ms, now);
    assert_eq!(saved[1].now_ms, now);
    assert_eq!(pipes.in_transit(), 4);
    assert_eq!(states(&pipes.replace(vec![])), saved);
}
