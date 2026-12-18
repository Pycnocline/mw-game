use std::collections::{BTreeMap, BTreeSet};

use mw_vault::roster::{Roster, TunnelError};
use mw_vault::tunnel::{channel_split, split_power, Kind};

fn none() -> BTreeSet<u32> {
    BTreeSet::new()
}

fn item_tunnel(outputs: usize) -> Roster {
    let mut r = Roster::new();
    assert!(r.create(1, "mine to mill", Kind::Item, 100, [0, 0, 0]));
    for i in 0..outputs {
        r.connect(1, i, 200 + i as u32, [10 + i as i32, 0, 0], &none())
            .unwrap();
    }
    r
}

#[test]
fn channel_tunnels_share_24_channels_among_all_exits() {
    assert_eq!(channel_split(&[25]), [24]);
    assert_eq!(channel_split(&[16, 16]), [16, 8], "never 24 per exit");
    assert_eq!(channel_split(&[3, 4]), [3, 4]);
}

#[test]
fn exits_are_served_in_turn_and_the_pointer_survives() {
    let mut r = item_tunnel(3);
    let mut got = [0u64; 3];
    let moved = r.forward(1, 0, 10, 1, &mut |slot, n| {
        got[slot] += n;
        n
    });
    assert_eq!((moved, got), (10, [4, 3, 3]));
    assert_eq!(r.get(1).unwrap().pointer, 1, "the next item goes to exit 2");
    // Exit 2 is full: the next item skips to exit 3.
    let mut order = Vec::new();
    r.forward(1, 0, 1, 1, &mut |slot, n| {
        order.push(slot);
        if slot == 1 {
            0
        } else {
            n
        }
    });
    assert_eq!(order, [1, 2]);
}

#[test]
fn an_exit_forwards_32_items_per_window_and_the_rest_waits() {
    let mut r = item_tunnel(1);
    let mut total = 0;
    assert_eq!(
        r.forward(1, 100, 33, 1, &mut |_, n| {
            total += n;
            n
        }),
        32
    );
    assert_eq!(
        r.forward(1, 999, 1, 1, &mut |_, n| n),
        0,
        "still the first window"
    );
    assert_eq!(
        r.forward(1, 1_000, 1, 1, &mut |_, n| n),
        1,
        "the next window opens"
    );
    assert_eq!(total, 32);
    assert_eq!(r.recent(1, 1_000), 33);
    assert_eq!(r.recent(1, 20_000), 0, "only the last ten seconds count");
}

#[test]
fn fluid_tunnels_move_4000_ml_per_window() {
    let mut r = Roster::new();
    r.create(2, "acid", Kind::Fluid, 1, [0, 0, 0]);
    r.connect(2, 0, 2, [5, 0, 0], &none()).unwrap();
    assert_eq!(r.forward(2, 0, 10_000, 1_000, &mut |_, n| n), 4_000);
    assert_eq!(r.forward(2, 1_000, 10_000, 1_000, &mut |_, n| n), 4_000);
}

#[test]
fn what_the_receiver_refuses_stays_at_the_source() {
    let mut r = item_tunnel(1);
    let mut room = 4;
    let moved = r.forward(1, 0, 10, 1, &mut |_, n| {
        let take = n.min(room);
        room -= take;
        take
    });
    assert_eq!(moved, 4, "six items stay in the input side");
    let mut r = item_tunnel(1);
    assert_eq!(r.forward(1, 0, 10, 1, &mut |_, _| 0), 0);
    assert_eq!(r.recent(1, 0), 0, "nothing moved, nothing counted");
}

#[test]
fn loops_are_refused_and_the_old_binding_stays() {
    let mut r = Roster::new();
    r.create(1, "a", Kind::Power, 1, [0, 0, 0]);
    r.create(2, "b", Kind::Power, 2, [9, 0, 0]);
    r.connect(1, 0, 10, [3, 0, 0], &BTreeSet::from([2]))
        .unwrap();
    // An exit of tunnel 2 that leads back to tunnel 1, directly or through itself, is refused.
    assert_eq!(
        r.connect(2, 0, 20, [4, 0, 0], &BTreeSet::from([1])),
        Err(TunnelError::Loop)
    );
    assert!(r.get(2).unwrap().outputs.is_empty());
    assert_eq!(
        r.connect(2, 0, 20, [4, 0, 0], &BTreeSet::from([2])),
        Err(TunnelError::Loop)
    );
    assert_eq!(
        r.connect(2, 3, 20, [4, 0, 0], &none()),
        Err(TunnelError::Slot)
    );
    assert_eq!(
        r.connect(9, 0, 20, [4, 0, 0], &none()),
        Err(TunnelError::Unknown)
    );
}

#[test]
fn a_loop_formed_later_pauses_the_ring_and_clears_when_broken() {
    let mut r = Roster::new();
    for id in 1..=3 {
        r.create(id, "t", Kind::Item, id * 10, [id as i32, 0, 0]);
        r.connect(id, 0, id * 10 + 1, [id as i32, 5, 0], &none())
            .unwrap();
    }
    let chain: BTreeMap<u32, BTreeSet<u32>> =
        BTreeMap::from([(1, BTreeSet::from([2])), (2, BTreeSet::from([3]))]);
    assert!(r.rewire(chain.clone()).is_empty());
    let mut ring = chain;
    ring.insert(3, BTreeSet::from([1]));
    assert_eq!(r.rewire(ring), BTreeSet::from([1, 2, 3]));
    assert!(r.is_paused(2));
    assert_eq!(
        r.forward(2, 0, 5, 1, &mut |_, n| n),
        0,
        "no forwarding inside the ring"
    );
    assert!(r
        .rewire(BTreeMap::from([(1, BTreeSet::from([2]))]))
        .is_empty());
    assert_eq!(r.forward(2, 0, 5, 1, &mut |_, n| n), 5);
}

#[test]
fn power_never_exceeds_what_came_in_and_endpoints_cost_standby() {
    assert_eq!(split_power(12, &[8, 8]), [8, 4]);
    assert_eq!(split_power(12, &[3, 3]), [3, 3]);
    let r = item_tunnel(2);
    assert_eq!(r.standby(1), 3, "input plus two exits, one unit each");
}

#[test]
fn the_roster_keeps_gaps_and_the_window_quota_through_removal_and_moves() {
    let mut r = item_tunnel(2);
    // Exit 1 uses its whole 32 at 900 ms.
    assert_eq!(r.forward(1, 900, 64, 1, &mut |_, n| n), 64);
    r.remove_endpoint(200);
    assert_eq!(
        r.get(1).unwrap().outputs[0].endpoint,
        None,
        "a gap, other exits keep working"
    );
    assert_eq!(r.highlight(1).len(), 3, "the gap still has coordinates");
    // Put an endpoint back at the original coordinates: the quota of the slot is still spent.
    assert!(!r.restore(1, 0, 300, [99, 0, 0], false), "wrong place");
    assert!(r.restore(1, 0, 300, [10, 0, 0], false));
    assert_eq!(
        r.forward(1, 999, 1, 1, &mut |slot, n| if slot == 0 { n } else { 0 }),
        0
    );
    // The old endpoint moved into another gap is still spent: endpoints remember their own usage.
    r.remove_endpoint(300);
    r.remove_endpoint(201);
    assert!(r.restore(1, 1, 200, [11, 0, 0], true));
    assert_eq!(r.forward(1, 999, 1, 1, &mut |_, n| n), 0);
    assert!(
        r.forward(1, 1_000, 1, 1, &mut |_, n| n) > 0,
        "a new window frees everything"
    );
}

#[test]
fn renaming_and_unknown_tunnels() {
    let mut r = item_tunnel(1);
    assert!(r.rename(1, "iron line"));
    assert_eq!(r.get(1).unwrap().name, "iron line");
    assert!(!r.rename(5, "x") && !r.create(1, "dup", Kind::Item, 1, [0, 0, 0]));
}
