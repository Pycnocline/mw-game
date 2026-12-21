//! 带泵线、限量线和筛线混在无泵线之间：休眠索引的结果必须与逐线轮询一致。

use mw_logistics::belt::{Line, LineState, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::LinkSet;
use mw_logistics::pump::{Drive, Pump};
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

fn states(set: &LinkSet) -> Vec<LineState> {
    set.items.iter().map(|l| l.line.capture()).collect()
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
        // 钟表泵线与普通线抢同一个来源。
        link(&a, &c, &[narrow, Segment::NORMAL]),
        link(&d, &b, &[Segment::NORMAL, narrow]),
        // 限量线只在入口腾空时看目的地存量。
        link(&b, &c, &[Segment::FAST]),
        link(&c, &a, &[Segment::NORMAL]),
        link(&c, &d, &[Segment::FAST, Segment::NORMAL]),
    ];
    items[1].pump = Some(Pump::started(Drive::Clockwork { turns: 12 }, 0));
    items[3].line.limit = Some(5);
    items[4].line.whitelist = vec![1, 4];
    (items, [a, b, c, d])
}

#[test]
fn pumps_limits_and_filters_among_sleeping_lines_match_polling() {
    let (lines, fast) = fixture();
    let (items, slow) = fixture();
    let mut hybrid = LinkSet::new(lines, Vec::new());
    let mut direct = LinkSet::polling(items, Vec::new());
    let mut now = 0;
    for n in 0..600 {
        now += [0, 1, 0, 31, 135, 2, 499, 0, 2003, 500][n % 10];
        for stores in [&fast, &slow] {
            if n % 5 == 0 {
                stores[n % 4].write().unwrap().take_any(3);
            }
            if n % 7 == 0 {
                stores[3].write().unwrap().give(Stack { item: 4, count: 4 });
            }
            if n % 13 == 0 {
                stores[0].write().unwrap().give(Stack { item: 1, count: 6 });
            }
        }
        for client in [&mut hybrid as &mut dyn PowerClient, &mut direct] {
            client.deliver(now);
            client.step(now, &[]);
        }
        for (a, b) in fast.iter().zip(&slow) {
            assert_eq!(*a.read().unwrap(), *b.read().unwrap(), "step {n}");
        }
        for query in [now, now + 150, now + 600] {
            assert_eq!(hybrid.next_event_ms(query), direct.next_event_ms(query));
        }
        if n % 11 == 0 {
            hybrid.materialize();
            assert_eq!(states(&hybrid), states(&direct), "step {n}");
        }
        if n % 29 == 0 {
            let (mut old, _) = hybrid.replace(vec![], vec![]);
            let mut want: Vec<_> = direct.items.iter().map(|l| l.line.capture()).collect();
            let got: Vec<_> = old.iter().map(|l| l.line.capture()).collect();
            assert_eq!(got, want);
            old.reverse();
            direct.items.reverse();
            want.reverse();
            hybrid.replace(old, vec![]);
        }
    }
    hybrid.materialize();
    assert_eq!(states(&hybrid), states(&direct));
}
