use mw_logistics::belt::{Line, Segment};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::store::{Chest, ItemStore, Tank};
use mw_logistics::view::place;
use mw_logistics::Stack;

fn stocked() -> Chest {
    let mut c = Chest::new(4, 64);
    c.give(Stack { item: 1, count: 40 });
    c
}

#[test]
fn event_stepping_matches_one_big_step() {
    let run = |event_wise: bool| {
        let mut line = Line::new(vec![Segment::NORMAL, Segment::FAST, Segment::NORMAL]);
        let (mut src, mut dst) = (stocked(), Chest::new(8, 64));
        if event_wise {
            while let Some(t) = line.next_event_ms().filter(|&t| t <= 12_000) {
                line.advance(t - line.now_ms(), &mut src, &mut dst);
            }
            line.advance(12_000 - line.now_ms(), &mut src, &mut dst);
        } else {
            line.advance(12_000, &mut src, &mut dst);
        }
        (
            src.total(),
            line.in_transit(),
            dst.total(),
            line.packets().collect::<Vec<_>>(),
        )
    };
    assert_eq!(run(true), run(false));
    let line = Line::new(vec![Segment::NORMAL]);
    assert_eq!(line.next_event_ms(), None);
}

#[test]
fn blocked_line_has_no_next_event() {
    let mut line = Line::new(vec![Segment::FAST]);
    let (mut src, mut full) = (stocked(), Chest::new(1, 0));
    line.advance(5_000, &mut src, &mut full);
    assert_eq!(line.next_event_ms(), None);
}

#[test]
fn packets_are_placed_in_route_cells_with_direction() {
    let route = [[0, 0, 0], [1, 0, 0], [2, 0, 0]];
    let mut line = Line::new(vec![Segment::NORMAL; 3]);
    let (mut src, mut dst) = (stocked(), Chest::new(8, 64));
    line.advance(1_250, &mut src, &mut dst);
    let v = place(&line, &route);
    assert_eq!(v.len(), 2);
    let (a, b) = (v[0], v[1]);
    assert_eq!(
        (a.cell, a.from, a.to, a.permille),
        ([0, 0, 0], None, Some([1, 0, 0]), 250)
    );
    assert_eq!(
        (b.cell, b.from, b.to, b.permille),
        ([1, 0, 0], Some([0, 0, 0]), Some([2, 0, 0]), 250)
    );
    // Last segment has no next cell.
    line.advance(1_000, &mut src, &mut dst);
    assert!(place(&line, &route)
        .iter()
        .any(|p| p.cell == [2, 0, 0] && p.to.is_none()));
}

#[test]
fn fluid_fill_and_event_time() {
    let mut line = FluidLine::new(vec![
        FluidSegment {
            capacity_ml: 1_000,
            rate_ml_per_s: 1_000
        };
        2
    ]);
    assert_eq!(line.next_event_ms(), None);
    let (mut src, mut dst) = (Tank::new(5_000), Tank::new(0));
    src.fill(1, 5_000).unwrap();
    line.advance(120, &mut src, &mut dst); // two ticks
                                           // 两个已支付的整刻加 20 ms 余量，第 3 次输送边界仍是 150 ms。
    assert_eq!(line.next_event_ms(), Some(150));
    assert_eq!(line.fill_permille(), [50, 50]);
    line.advance(29, &mut src, &mut dst);
    assert_eq!(line.next_event_ms(), Some(150));
    assert_eq!(line.fill_permille(), [50, 50]);
    line.advance(1, &mut src, &mut dst);
    assert_eq!(line.fill_permille(), [50, 100]);
    assert_eq!(line.next_event_ms(), Some(200));
}
