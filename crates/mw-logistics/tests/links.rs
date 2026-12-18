use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{ItemLink, Shared};
use mw_logistics::links::{drain_cargo, LinkSet, SharedLinks};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_power::PowerClient;
use std::cell::RefCell;
use std::rc::Rc;

fn chest(items: u32) -> Shared<Chest> {
    let mut c = Chest::new(8, 64);
    if items > 0 {
        c.give(Stack {
            item: 1,
            count: items,
        });
    }
    Rc::new(RefCell::new(c))
}

fn link(src: &Shared<Chest>, dst: &Shared<Chest>, segs: usize) -> ItemLink {
    ItemLink {
        line: Line::new(vec![Segment::NORMAL; segs]),
        pump: None,
        motor: None,
        src: src.clone(),
        dst: dst.clone(),
    }
}

fn drive(c: &mut dyn PowerClient, until: u64) {
    let mut now = 0;
    c.step(now, &[]);
    while let Some(e) = c.next_event_ms(now).filter(|&e| e <= until) {
        now = e;
        c.step(now, &[]);
    }
    c.step(until, &[]);
}

#[test]
fn a_set_runs_each_line_like_it_would_alone() {
    let (a, b, c, d) = (chest(30), chest(0), chest(30), chest(0));
    let mut set = LinkSet::default();
    set.replace(vec![link(&a, &b, 3), link(&c, &d, 5)], vec![]);
    drive(&mut set, 20_000);
    let (a2, b2, c2, d2) = (chest(30), chest(0), chest(30), chest(0));
    let (mut l1, mut l2) = (link(&a2, &b2, 3), link(&c2, &d2, 5));
    drive(&mut l1, 20_000);
    drive(&mut l2, 20_000);
    assert_eq!(b.borrow().total(), b2.borrow().total());
    assert_eq!(d.borrow().total(), d2.borrow().total());
    assert_eq!(a.borrow().total(), a2.borrow().total());
    assert!(b.borrow().total() > 0 && d.borrow().total() > 0);
}

#[test]
fn stepping_the_same_instant_twice_changes_nothing() {
    let (a, b) = (chest(30), chest(0));
    let mut set = LinkSet::default();
    set.replace(vec![link(&a, &b, 3)], vec![]);
    drive(&mut set, 9_000);
    let before = (
        a.borrow().total(),
        b.borrow().total(),
        set.items[0].line.in_transit(),
    );
    set.step(9_000, &[]);
    set.step(9_000, &[]);
    assert_eq!(
        before,
        (
            a.borrow().total(),
            b.borrow().total(),
            set.items[0].line.in_transit()
        )
    );
}

#[test]
fn replacing_returns_the_old_lines_and_all_their_cargo() {
    let (a, b) = (chest(40), chest(0));
    let shared = Rc::new(RefCell::new(LinkSet::default()));
    let mut driver = SharedLinks(shared.clone());
    shared.borrow_mut().replace(vec![link(&a, &b, 6)], vec![]);
    drive(&mut driver, 2_500);
    let in_line = shared.borrow().items[0].line.in_transit();
    assert!(in_line > 0, "something is on its way");
    let (mut old, _) = shared.borrow_mut().replace(vec![], vec![]);
    let back = drain_cargo(&mut old);
    assert_eq!(back.iter().map(|s| s.count).sum::<u32>(), in_line);
    assert_eq!(a.borrow().total() + b.borrow().total() + in_line, 40);
    assert_eq!(driver.next_event_ms(2_500), None);
}
