use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::{FluidLink, ItemLink, Shared};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::grid::MotorPort;
use mw_logistics::pump::{Drive, Pump};
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::Stack;
use mw_power::{Port, PowerClient};
use std::sync::{Arc, RwLock};

fn chest(items: u32, slots: usize) -> Shared<Chest> {
    let mut c = Chest::new(slots, 64);
    if items > 0 {
        c.give(Stack {
            item: 1,
            count: items,
        });
    }
    Arc::new(RwLock::new(c))
}

fn link(src: &Shared<Chest>, dst: &Shared<Chest>, pump: Option<Pump>) -> ItemLink {
    let port = Port {
        node: 0,
        tier: 0,
        width: 1,
        seq: 1,
    };
    ItemLink {
        line: Line::new(vec![Segment::NORMAL, Segment::FAST, Segment::NORMAL]),
        pump,
        motor: Some(MotorPort { port, min_tier: 0 }),
        src: src.clone(),
        dst: dst.clone(),
    }
}

/// Steps a client the way the world driver does: at every event it names.
fn drive(c: &mut dyn PowerClient, until: u64, grant: u64) {
    let mut now = 0;
    c.step(now, &[]);
    while let Some(e) = c.next_event_ms(now).filter(|&e| e <= until) {
        now = e;
        let g: Vec<u64> = c.requests(now).iter().map(|_| grant).collect();
        c.step(now, &g);
    }
    c.step(until, &[]);
}

#[test]
fn plain_link_matches_one_big_step_and_repeating_a_step_changes_nothing() {
    let (src, dst) = (chest(40, 4), chest(0, 8));
    let mut a = link(&src, &dst, None);
    drive(&mut a, 12_000, 0);
    a.step(12_000, &[]);
    let (src2, dst2) = (chest(40, 4), chest(0, 8));
    let mut b = link(&src2, &dst2, None);
    let mut s = src2.write().unwrap();
    let mut d = dst2.write().unwrap();
    b.line.advance(12_000, &mut *s, &mut *d);
    assert_eq!(
        (src.read().unwrap().total(), dst.read().unwrap().total()),
        (s.total(), d.total())
    );
    assert_eq!(
        src.read().unwrap().total() + a.line.in_transit() + dst.read().unwrap().total(),
        40
    );
}

#[test]
fn motor_pulls_once_per_second_only_when_granted_and_skipped_pulses_are_lost() {
    let (src, dst) = (chest(100, 4), chest(0, 8));
    let mut l = link(&src, &dst, Some(Pump::new(Drive::Motor)));
    assert!(l.requests(500).is_empty());
    assert_eq!(l.requests(1_000).len(), 1);
    assert_eq!(l.requests(1_000)[0].demand, 2);
    drive(&mut l, 5_000, 2); // pulses at 1..5 s, each granted
    assert_eq!(src.read().unwrap().total(), 100 - 5 * 4);
}

#[test]
fn unpowered_motor_leaves_stock_and_does_not_catch_up_later() {
    let (src, dst) = (chest(100, 4), chest(0, 8));
    let mut l = link(&src, &dst, Some(Pump::new(Drive::Motor)));
    drive(&mut l, 3_000, 0);
    assert_eq!(src.read().unwrap().total(), 100);
    // Power returns: the pulse due now counts, the three missed ones do not.
    l.step(4_000, &[2]);
    assert_eq!(src.read().unwrap().total(), 96);
    l.step(4_000, &[2]);
    assert_eq!(
        src.read().unwrap().total(),
        96,
        "same instant twice pulls once"
    );
}

#[test]
fn fluid_link_conserves_and_stops_when_full() {
    let src: Shared<Tank> = Arc::new(RwLock::new(Tank::new(5_000)));
    src.write().unwrap().fill(1, 5_000).unwrap();
    let dst: Shared<Tank> = Arc::new(RwLock::new(Tank::new(700)));
    let line = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    let mut l = FluidLink {
        line,
        src: src.clone(),
        dst: dst.clone(),
    };
    drive(&mut l, 20_000, 0);
    assert_eq!(dst.read().unwrap().amount(), 700);
    assert_eq!(
        src.read().unwrap().amount() + l.line.in_transit() + 700,
        5_000
    );
}

#[test]
fn fluid_client_does_not_count_partial_ticks_twice() {
    let src = Arc::new(RwLock::new(Tank::new(5000)));
    src.write().unwrap().fill(1, 1000).unwrap();
    let mut link = FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(0)]),
        src: src.clone(),
        dst: Arc::new(RwLock::new(Tank::new(5000))),
    };
    for now in [16, 32, 48, 48] {
        link.step(now, &[]);
    }
    assert_eq!(src.read().unwrap().amount(), 1000, "第一刻尚未到期");
    link.step(50, &[]);
    assert_eq!(src.read().unwrap().amount(), 950);
    link.step(64, &[]);
    assert_eq!(link.next_event_ms(64), Some(100));
    for now in (65..=1000).step_by(17) {
        link.step(now, &[]);
    }
    link.step(1000, &[]);
    assert_eq!(link.dst.read().unwrap().amount(), 950);
    assert_eq!(link.line.in_transit(), 50);
}

#[test]
fn in_flight_shortcut_retries_a_full_receiver_at_the_same_instant() {
    let (src, dst) = (chest(12, 1), chest(64, 1));
    let mut l = link(&src, &dst, None);
    for now in [0, 39, 40, 999, 1_000, 1_499, 1_500, 2_000, 2_499, 2_500] {
        l.deliver(now);
        assert_eq!(l.line.now_ms(), now);
        assert_eq!(src.read().unwrap().total() + l.line.in_transit(), 12);
    }
    assert_eq!(l.line.in_transit(), 12);
    dst.write().unwrap().take_any(3);
    l.step(2_500, &[]);
    assert_eq!(dst.read().unwrap().total(), 64);
    assert_eq!(l.line.in_transit(), 9);
}

#[test]
fn idle_fluid_jump_preserves_fractional_budgets_when_flow_resumes() {
    let segments = [3, 0, 9, 27].map(|rate| FluidSegment {
        capacity_ml: 100,
        rate_ml_per_s: rate,
    });
    let mut a = FluidLine::new(segments.to_vec());
    let mut b = a.clone();
    let (mut s, mut d) = (Tank::new(500), Tank::new(500));
    let (mut ss, mut dd) = (s.clone(), d.clone());
    for dt in [17, 150, 1_001, 60_038] {
        a.advance(dt, &mut s, &mut d);
        for _ in 0..dt {
            b.advance(1, &mut ss, &mut dd);
        }
        assert_eq!(a.capture(), b.capture());
        assert_eq!(a.blocked, b.blocked);
    }
    s.fill(1, 50).unwrap();
    ss.fill(1, 50).unwrap();
    a.advance(2_025, &mut s, &mut d);
    for _ in 0..2_025 {
        b.advance(1, &mut ss, &mut dd);
    }
    assert_eq!(a.capture(), b.capture());
    assert_eq!((s, d), (ss, dd));
}

#[test]
fn item_link_matches_exact_elapsed_ms_across_partial_steps() {
    let (src, dst) = (chest(20, 4), chest(0, 8));
    let mut a = link(&src, &dst, None);
    let (src2, dst2) = (chest(20, 4), chest(0, 8));
    let mut b = link(&src2, &dst2, None);
    for now in [16, 32, 48, 48, 50, 64, 999, 1_000, 1_499, 1_500, 2_500] {
        a.step(now, &[]);
        assert_eq!(a.line.now_ms(), now);
        assert!(a.next_event_ms(now).is_none_or(|t| t > now));
    }
    b.step(2_500, &[]);
    assert_eq!(
        (
            src.read().unwrap().total(),
            dst.read().unwrap().total(),
            a.line.in_transit()
        ),
        (
            src2.read().unwrap().total(),
            dst2.read().unwrap().total(),
            b.line.in_transit()
        )
    );
}

#[test]
fn empty_fluid_link_with_partial_tick_reports_exact_tick_boundary() {
    let src = Arc::new(RwLock::new(Tank::new(5000)));
    let mut link = FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(0)]),
        src: src.clone(),
        dst: Arc::new(RwLock::new(Tank::new(5000))),
    };
    link.deliver(23);
    assert_eq!(link.next_event_ms(23), None);
    src.write().unwrap().fill(1, 100).unwrap();
    assert_eq!(link.next_event_ms(23), Some(50));
    link.deliver(50);
    assert_eq!(src.read().unwrap().amount(), 50);
    assert_eq!(link.line.in_transit(), 50);
}
