use mw_logistics::belt::{Line, Segment};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;

const IRON: u32 = 1;
const COAL: u32 = 2;

fn chest_with(n: u32) -> Chest {
    let mut c = Chest::new(64, 64);
    assert_eq!(
        c.give(Stack {
            item: IRON,
            count: n
        }),
        n
    );
    c
}

fn run(segs: Vec<Segment>, until: &[u64]) -> Vec<u32> {
    let mut line = Line::new(segs);
    let (mut src, mut dst) = (chest_with(1_000), Chest::new(64, 64));
    let mut t = 0;
    until
        .iter()
        .map(|&u| {
            line.advance(u - t, &mut src, &mut dst);
            t = u;
            dst.total()
        })
        .collect()
}

#[test]
fn five_normal_segments_match_the_hand_table() {
    let n = || vec![Segment::NORMAL; 5];
    // First packet at 5000, second at 6000, then 4 items per second.
    assert_eq!(
        run(n(), &[4_999, 5_000, 5_999, 6_000, 9_000]),
        [0, 4, 4, 8, 20]
    );
}

#[test]
fn mixed_line_first_packet_adds_up_and_slowest_segment_limits_rate() {
    let mut segs = vec![Segment::FAST; 5];
    segs[2] = Segment::NORMAL;
    // 4 * 500 + 1000 = 3000, then one packet per 1000 ms.
    assert_eq!(
        run(segs, &[2_999, 3_000, 3_999, 4_000, 7_000]),
        [0, 4, 4, 8, 20]
    );
}

#[test]
fn all_fast_line_carries_eight_per_second() {
    assert_eq!(
        run(vec![Segment::FAST; 5], &[2_499, 2_500, 3_000, 5_500]),
        [0, 4, 8, 28]
    );
}

#[test]
fn full_receiver_keeps_cargo_in_place_and_nothing_is_lost() {
    let mut line = Line::new(vec![Segment::FAST; 3]);
    let mut src = chest_with(40);
    let mut dst = Chest::new(1, 6); // room for 6 items
    line.advance(60_000, &mut src, &mut dst);
    assert_eq!(dst.total(), 6);
    assert_eq!(src.total() + line.in_transit() + dst.total(), 40);
    // Last segment holds the 2 refused items, the others are packed behind.
    assert_eq!(line.packets().count(), 3);
    // Freeing space lets the stuck cargo continue at once.
    let mut dst2 = Chest::new(8, 64);
    line.advance(0, &mut src, &mut dst2);
    assert_eq!(dst2.total(), 2);
}

#[test]
fn update_step_size_does_not_change_the_result() {
    let state = |step: u64| {
        let mut line = Line::new(vec![Segment::NORMAL, Segment::FAST, Segment::NORMAL]);
        let (mut src, mut dst) = (chest_with(100), Chest::new(64, 64));
        let mut t = 0;
        while t < 20_000 {
            line.advance(step, &mut src, &mut dst);
            t += step;
        }
        (
            src.total(),
            line.in_transit(),
            dst.total(),
            line.packets().collect::<Vec<_>>(),
        )
    };
    assert_eq!(state(1), state(20_000));
    assert_eq!(state(8), state(250));
}

#[test]
fn whitelist_filters_what_enters() {
    let mut src = Chest::new(2, 64);
    src.give(Stack {
        item: COAL,
        count: 8,
    });
    src.give(Stack {
        item: IRON,
        count: 8,
    });
    let mut line = Line::new(vec![Segment::FAST]);
    line.whitelist = vec![IRON];
    let mut dst = Chest::new(8, 64);
    line.advance(10_000, &mut src, &mut dst);
    assert_eq!(
        (dst.count_of(IRON), dst.count_of(COAL), src.count_of(COAL)),
        (8, 0, 8)
    );
}
