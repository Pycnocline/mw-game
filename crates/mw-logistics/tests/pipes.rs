use mw_logistics::belt::Segment;
use mw_logistics::pipes::Pipes;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Blocked, Cell, Stack};

const A: Cell = [0, 0, 0];
const B: Cell = [1, 0, 0];
const C: Cell = [2, 0, 0];
const D: Cell = [1, 1, 0];

fn ore(count: u32) -> Stack {
    Stack { item: 1, count }
}

fn net(cells: &[Cell], source: u32) -> Pipes {
    let mut p = Pipes::default();
    for &c in cells {
        assert!(p.install(c, Segment::NORMAL));
    }
    let mut chest = Chest::new(1, 64);
    chest.give(ore(source));
    p.attach(A, chest, None).unwrap();
    p
}

fn target(p: &Pipes) -> Option<Cell> {
    p.packets().next().unwrap().1.destination
}

#[test]
fn timed_route_takes_seven_fast_cells_over_five_mixed_cells() {
    let mut p = net(&[], 16);
    let end = [4, 0, 0];
    for x in 0..5 {
        let straight = if x == 0 || x == 4 {
            Segment::FAST
        } else {
            Segment::NORMAL
        };
        p.install([x, 0, 0], straight);
        p.install([x, 1, 0], Segment::FAST);
    }
    p.attach(end, Chest::new(1, 64), Some(0)).unwrap();
    assert_eq!(p.send(A, 1, 16), Ok(4));
    p.advance(500);
    assert_eq!(p.packets().next().unwrap().0, [0, 1, 0]);
    p.advance(2_999);
    assert_eq!(p.chest(end).unwrap().total(), 0);
    p.advance(1);
    assert_eq!(p.chest(end).unwrap().total(), 4);
}

#[test]
fn round_robin_at_common_fork_skips_full_receiver() {
    let e = [1, -1, 0];
    let mut p = net(&[A, B, C, D, e], 32);
    for at in [C, D, e] {
        p.attach(at, Chest::new(1, 64), Some(3)).unwrap();
    }
    for expected in [e, D, C, e, D] {
        p.send(A, 1, 4).unwrap();
        assert_eq!(target(&p), Some(expected));
        p.advance(3_000);
    }
    assert_eq!(p.give(C, ore(64)), 60);
    p.send(A, 1, 4).unwrap();
    assert_eq!(target(&p), Some(e));
}

#[test]
fn two_inputs_share_one_service_slot_and_alternate_under_contention() {
    let mut p = net(&[A, B, C], 32);
    p.attach(C, Chest::new(1, 64), None).unwrap();
    p.give(C, ore(32));
    p.attach(B, Chest::new(1, 64), Some(1)).unwrap();
    p.send(A, 1, 4).unwrap();
    p.send(C, 1, 4).unwrap();
    for (i, at) in [A, C, A, C, A, C].into_iter().enumerate() {
        p.advance(1_000);
        let on_trunk = p.packets().find(|(c, _)| *c == B).unwrap().1;
        assert_eq!((on_trunk.origin, on_trunk.elapsed_ms), (at, 0));
        assert_eq!(p.chest(B).unwrap().total(), i as u32 * 4);
        assert_eq!(p.send(at, 1, 4), Ok(4));
    }
}

#[test]
fn a_missing_destination_redirects_from_current_position_with_elapsed_time() {
    let mut p = net(&[A, B, C, D], 4);
    p.attach(C, Chest::new(1, 8), Some(2)).unwrap();
    p.attach(D, Chest::new(1, 8), Some(1)).unwrap();
    p.send(A, 1, 4).unwrap();
    assert_eq!(target(&p), Some(C));
    p.advance(1_500);
    assert_eq!(p.detach(C).unwrap().total(), 0);
    p.advance(0);
    assert_eq!(target(&p), Some(D));
    assert_eq!(p.give(D, ore(8)), 4);
    p.advance(1_499);
    assert_eq!(p.chest(D).unwrap().total(), 4);
    p.advance(1);
    assert_eq!(p.chest(D).unwrap().total(), 8);
    assert_eq!(p.packets().count(), 0);
}

#[test]
fn orphan_waits_then_returns_exactly_once_even_when_source_was_full() {
    let mut p = net(&[A, B, C], 4);
    p.attach(C, Chest::new(1, 4), Some(1)).unwrap();
    p.send(A, 1, 4).unwrap();
    p.advance(1_200);
    p.detach(C);
    p.advance(u64::MAX);
    let (at, packet) = p.packets().next().unwrap();
    assert_eq!((at, packet.blocked), (B, Some(Blocked::NoRoute)));
    assert_eq!(p.give(A, ore(80)), 64);
    assert!(p.recall(B));
    assert!(!p.recall(B));
    p.advance(100_000);
    assert_eq!(
        p.packets().next().unwrap().1.blocked,
        Some(Blocked::ReceiverFull)
    );
    p.take(A, 1, 4);
    p.advance(999);
    assert_eq!(p.chest(A).unwrap().total(), 60);
    p.advance(1);
    assert_eq!(p.chest(A).unwrap().total(), 64);
    assert_eq!(p.packets().count(), 0);
}

#[test]
fn broken_trunk_retains_reservation_and_repair_finds_an_alternate_path() {
    let mut p = net(&[A, B, C], 4);
    p.attach(C, Chest::new(1, 4), Some(1)).unwrap();
    p.send(A, 1, 4).unwrap();
    p.advance(999);
    assert_eq!(p.remove(B).unwrap().contents(), None);
    p.advance(100_000);
    assert_eq!(p.give(C, ore(4)), 0);
    assert_eq!(target(&p), Some(C));
    for x in 0..3 {
        p.install([x, 1, 0], Segment::NORMAL);
    }
    p.advance(3_999);
    assert_eq!(p.chest(C).unwrap().total(), 0);
    p.advance(1);
    assert_eq!(p.chest(C).unwrap().total(), 4);
}

#[test]
fn sealed_pipe_releases_and_reacquires_space_while_loose_cargo_exits_once() {
    let mut p = net(&[A, B, C], 8);
    p.attach(C, Chest::new(1, 4), Some(0)).unwrap();
    p.send(A, 1, 4).unwrap();
    p.advance(1_999);
    let sealed = p.remove(B).unwrap();
    let packet = sealed.contents().unwrap();
    assert_eq!((packet.elapsed_ms, packet.destination), (999, None));
    assert_eq!(p.packets().count(), 0);
    assert_eq!(p.give(C, ore(5)), 4);
    p.restore(B, sealed).unwrap();
    p.advance(1);
    assert_eq!(target(&p), None);
    p.take(C, 1, 4);
    p.advance(0);
    assert_eq!(p.packets().next().unwrap().0, C);
    let (_, drop) = p.remove(C).unwrap().unpack();
    assert_eq!(drop, Some(ore(4)));
    assert!(p.remove(C).is_none());
    assert_eq!(p.give(C, ore(5)), 4);
}

#[test]
fn bottleneck_and_other_inbound_packets_limit_extraction_across_item_kinds() {
    let mut p = net(&[A, C, D], 16);
    p.install(
        B,
        Segment {
            service_ms: 1_000,
            packet: 3,
        },
    );
    p.attach(C, Chest::new(1, 5), Some(1)).unwrap();
    p.attach(D, Chest::new(1, 5), None).unwrap();
    p.give(D, ore(5));
    assert_eq!(p.send(A, 1, 4), Ok(3));
    assert_eq!(p.give(C, Stack { item: 2, count: 8 }), 0);
    assert_eq!(p.send(D, 1, 4), Ok(2));
    p.advance(1_000);
    assert_eq!(p.send(A, 1, 4), Err(Blocked::ReceiverFull));
    assert_eq!(p.chest(A).unwrap().total(), 13);
    p.advance(3_000);
    assert_eq!(p.chest(C).unwrap().total(), 5);
}

#[test]
fn busy_exit_loses_to_an_equally_fast_free_exit() {
    let left = [-1, 0, 0];
    let mut p = net(&[A, B, left], 4);
    for at in [B, left] {
        p.attach(at, Chest::new(1, 64), Some(1)).unwrap();
    }
    p.give(left, ore(4));
    p.send(left, 1, 4).unwrap();
    p.send(A, 1, 4).unwrap();
    let (_, packet) = p.packets().find(|(c, _)| *c == A).unwrap();
    assert_eq!(packet.destination, Some(B));
    p.advance(3000);
    assert_eq!(p.chest(B).unwrap().total(), 8);
}

#[test]
fn head_on_packets_wait_without_spinning_and_can_be_recalled() {
    let mut p = net(&[A, B], 4);
    let source = p.detach(A).unwrap();
    p.attach(A, source, Some(0)).unwrap();
    p.attach(B, Chest::new(1, 8), Some(0)).unwrap();
    p.give(B, ore(4));
    for at in [A, B] {
        p.send(at, 1, 4).unwrap();
    }
    p.advance(u64::MAX);
    assert_eq!(p.next_ms(), None);
    assert!(p
        .packets()
        .all(|(_, packet)| packet.blocked == Some(Blocked::ReceiverFull)));
    assert_eq!(p.packets().count(), 2);
    assert!(p.recall(A));
    p.advance(1000);
    assert_eq!(p.chest(A).unwrap().total(), 8);
    assert_eq!(p.packets().count(), 0);
}

#[test]
fn invalid_segment_and_unreachable_receiver_cannot_extract() {
    let mut p = net(&[A, C], 4);
    assert!(!p.install(
        B,
        Segment {
            service_ms: 0,
            packet: 4
        }
    ));
    assert!(!p.install(
        B,
        Segment {
            service_ms: 1,
            packet: 0
        }
    ));
    p.attach(C, Chest::new(1, 8), Some(0)).unwrap();
    assert_eq!(p.send(A, 1, 4), Err(Blocked::NoRoute));
    assert_eq!(p.chest(A).unwrap().total(), 4);
    assert_eq!(p.packets().count(), 0);
}
