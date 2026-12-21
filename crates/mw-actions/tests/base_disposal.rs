//! 弃置与取回用真实玩家域、容器域和动作表。
mod basekit;
use basekit::{
    terrain::{BIN, CHEST},
    World, AHEAD, ME,
};
use mw_actions::{
    base::disposal::{confirm_bin, RECOVER_BIN},
    Action, ContainerOp, Request,
};
use mw_mod_containers::disposal::{Disposal, DisposalSummary, Disposals};
use mw_runtime::action::{Reject, ResKey};

fn setup() -> World {
    let mut w = World::new();
    w.put_block(AHEAD, BIN);
    w.join(ME, &[("dirt", 7)]);
    w
}
fn confirm(w: &World) -> ContainerOp {
    confirm_bin(&w.reg, w.players.core(ME).unwrap().active()).unwrap()
}
fn req(w: &mut World, op: ContainerOp) -> Request {
    w.request(ME, Action::Container { pos: AHEAD, op })
}
fn discard(w: &mut World) {
    let op = confirm(w);
    let r = req(w, op);
    let out = w.exec(&r).unwrap();
    assert!(out.handoff.is_some());
    assert_eq!(w.count_in_inv(ME, "dirt"), 0);
}

#[test]
fn only_the_confirmed_stack_at_a_reachable_bin_can_be_destroyed() {
    let mut w = setup();
    let op = confirm(&w);
    w.join(ME, &[("dirt", 8)]);
    let r = req(&mut w, op);
    assert!(w.exec(&r).is_err());
    w.join(ME, &[("stone", 7)]);
    assert!(w.exec(&r).is_err());
    w.join(ME, &[("dirt", 7)]);
    w.put_block(AHEAD, CHEST);
    assert!(w.exec(&r).is_err());
    let pos = [0, 65, 20];
    w.put_block(pos, BIN);
    let far = w.request(ME, Action::Container { pos, op });
    assert_eq!(w.exec(&far).unwrap_err(), Reject::OutOfReach);
    assert_eq!(w.count_in_inv(ME, "dirt"), 7);
    assert!(w.chests.disposals.get(AHEAD).is_none());
}

#[test]
fn roundtrip_and_recovery_once_at_last_valid_millisecond() {
    let mut w = setup();
    discard(&mut w);
    let bytes = w.chests.disposals.encode().unwrap();
    w.chests.disposals = Disposals::decode(&bytes, &w.reg).unwrap();
    let mut r = req(&mut w, RECOVER_BIN);
    r.now_ms = 61_000;
    w.exec(&r).unwrap();
    assert_eq!(w.count_in_inv(ME, "dirt"), 7);
    let r = req(&mut w, RECOVER_BIN);
    assert!(w.exec(&r).is_err());
}

#[test]
fn no_space_rolls_back_then_expiry_at_exactly_one_minute() {
    let mut w = setup();
    discard(&mut w);
    w.fill_inventory(ME, 0, 0);
    let mut r = req(&mut w, RECOVER_BIN);
    assert!(w.exec(&r).is_err());
    assert_eq!(
        w.chests
            .disposals
            .get(AHEAD)
            .unwrap()
            .summary(61_000)
            .stacks,
        1
    );
    w.join(ME, &[]);
    r.now_ms = 61_001;
    assert!(w.exec(&r).is_err());
    assert_eq!(w.count_in_inv(ME, "dirt"), 0);
}

#[test]
fn breaking_a_bin_removes_the_history_before_replacement() {
    let mut w = setup();
    discard(&mut w);
    let r = w.request(
        ME,
        Action::Break {
            pos: AHEAD,
            face: 0,
        },
    );
    w.exec(&r).unwrap();
    assert!(w.chests.disposals.get(AHEAD).is_none());
}

#[test]
fn last_ten_keep_distinct_data_newest_first_and_fail_closed_on_bad_bytes() {
    let w = setup();
    let mut d = Disposal::default();
    let key = |n| ResKey::new("dirt", vec![("tag".into(), vec![n])]);
    for i in 1..=11 {
        d.append(500, key(i), i.into()).unwrap();
    }
    let mut ds = Disposals::default();
    ds.set(AHEAD, Some(d));
    let mut b = ds.encode().unwrap();
    let mut site = Disposals::decode(&b, &w.reg)
        .unwrap()
        .get(AHEAD)
        .unwrap()
        .clone();
    let items = site.recover(501);
    assert_eq!(items.len(), 10);
    assert_eq!(items[0], (key(11), 11));
    assert_eq!(items[9], (key(2), 2));
    for n in 0..b.len() {
        assert!(Disposals::decode(&b[..n], &w.reg).is_err())
    }
    b.push(0);
    assert!(Disposals::decode(&b, &w.reg).is_err());
    for data in [b"DSQ1\x0b".as_slice(), b"DSQ1\x01!", b"DSQ1"] {
        assert!(DisposalSummary::decode(data).is_none())
    }
}
