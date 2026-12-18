use mw_logistics::belt::{Line, Segment};
use mw_logistics::pump::{Drive, Power, Pump};
use mw_logistics::store::{Chest, ItemStore, Nothing};
use mw_logistics::{Blocked, Stack};

struct Grid(u32);
impl Power for Grid {
    fn draw(&mut self, u: u32) -> bool {
        if self.0 >= u {
            self.0 -= u;
            true
        } else {
            false
        }
    }
}

fn stocked(n: u32) -> Chest {
    let mut c = Chest::new(64, 64);
    c.give(Stack { item: 1, count: n });
    c
}

fn line() -> Line {
    Line::new(vec![Segment::NORMAL; 3])
}

#[test]
fn hand_crank_sends_one_packet_per_crank_and_ignores_repeats() {
    let (mut src, mut dst, mut p) = (stocked(20), Chest::new(8, 64), Pump::new(Drive::Hand));
    let mut l = line();
    for t in [0, 1_000, 2_000] {
        l.advance(t - l.now_ms(), &mut Nothing, &mut dst);
        assert!(p.pulse(&mut l, &mut src, &mut Grid(0)).is_ok());
    }
    assert_eq!(src.total(), 8);

    let (mut src, mut p, mut l) = (stocked(20), Pump::new(Drive::Hand), line());
    assert!(p.pulse(&mut l, &mut src, &mut Grid(0)).is_ok());
    for _ in 0..2 {
        assert_eq!(
            p.pulse(&mut l, &mut src, &mut Grid(0)),
            Err(Blocked::ReceiverFull)
        );
    }
    assert_eq!(src.total(), 16);
}

#[test]
fn clockwork_pulls_once_a_second_for_twenty_turns_then_asks_for_winding() {
    let (mut src, mut dst) = (stocked(200), Chest::new(64, 64));
    let (mut p, mut l) = (
        Pump::new(Drive::Clockwork { turns: 0 }),
        Line::new(vec![Segment::FAST; 2]),
    );
    assert_eq!(p.wind(25, 0), 20);
    p.run(20_000, &mut l, &mut src, &mut dst, &mut Grid(0));
    assert_eq!(src.total(), 120); // 20 packs of 4 left the source: 80 items
    p.run(25_000, &mut l, &mut src, &mut dst, &mut Grid(0));
    assert_eq!((src.total(), dst.total()), (120, 80));
    assert_eq!(
        p.pulse(&mut l, &mut src, &mut Grid(0)),
        Err(Blocked::NeedsWinding)
    );
}

#[test]
fn time_slicing_does_not_change_a_motor_run() {
    let go = |step: u64| {
        let (mut src, mut dst, mut g) = (stocked(100), Chest::new(64, 64), Grid(30));
        let (mut p, mut l) = (Pump::new(Drive::Motor), line());
        let mut t = 0;
        while t < 40_000 {
            t += step;
            p.run(t, &mut l, &mut src, &mut dst, &mut g);
        }
        (src.total(), l.in_transit(), dst.total(), g.0)
    };
    assert_eq!(go(40_000), go(250));
    let (s, tr, d, left) = go(1_000);
    assert_eq!((s + tr + d, left), (100, 0)); // 15 pulses use all 30 units
    assert_eq!(s, 40);
}

#[test]
fn motor_without_power_leaves_stock_untouched() {
    let (mut src, mut p, mut l) = (stocked(10), Pump::new(Drive::Motor), line());
    assert_eq!(
        p.pulse(&mut l, &mut src, &mut Grid(1)),
        Err(Blocked::NoPower)
    );
    assert_eq!(src.total(), 10);
    assert!(l.entry_free());
}
