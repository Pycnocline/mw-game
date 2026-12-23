//! 航线规则：时刻按手算核对，货物总数不变，分步与读档不影响结果。

use mw_sea_lane::{Lanes, LinkError, Pos, BOX, HOLD, PATIENCE_MS, YARD};

const A: Pos = [0, 64, 0];
const B: Pos = [160, 64, 0];
/// 160 格，每秒 16 格，正好 10 秒。
const SAIL_MS: u64 = 10_000;

fn pair(cranes: u32) -> Lanes {
    let mut l = Lanes::default();
    l.set_port(A, cranes);
    l.set_port(B, cranes);
    l.link(A, B).unwrap();
    l
}

/// 两座码头和船上一共有多少件。
fn all(l: &Lanes) -> u64 {
    let yard = |p| {
        let (out, inn) = l.yards(p).unwrap();
        out.values().chain(inn.values()).sum::<u64>()
    };
    yard(A) + yard(B) + l.voyages().map(|v| v.loaded).sum::<u64>()
}

#[test]
fn one_box_crosses_on_time() {
    let mut l = pair(1);
    assert_eq!(l.deliver(A, 7, BOX), BOX);
    // 吊一箱 4 秒，等 20 秒没有新货开船，走 10 秒，进卸货一刻后再吊 4 秒。
    let sails = 4_000 + PATIENCE_MS;
    l.advance(sails - 50);
    assert_eq!(l.voyage(A).unwrap().left_ms, None);
    l.advance(50);
    let v = l.voyage(A).unwrap();
    assert_eq!((v.from, v.to, v.total_ms), (A, B, SAIL_MS));
    assert_eq!((v.left_ms, v.loaded), (Some(SAIL_MS), BOX));
    l.advance(SAIL_MS + 4_000 - 50);
    assert_eq!(l.collect(B, 7, 99), 0);
    l.advance(50);
    assert_eq!(l.collect(B, 7, 99), BOX);
    assert_eq!(all(&l), 0);
}

#[test]
fn a_full_ship_does_not_wait_and_more_cranes_load_faster() {
    let ready = |cranes: u32| {
        let mut l = pair(cranes);
        l.deliver(A, 1, HOLD + BOX);
        let mut ms = 0;
        while l.voyage(A).unwrap().left_ms.is_none() {
            l.advance(50);
            ms += 50;
        }
        assert_eq!(l.voyage(A).unwrap().loaded, HOLD);
        ms
    };
    // 64 箱，一台 256 秒，四台 64 秒。
    assert_eq!((ready(1), ready(4)), (256_000, 64_000));
}

#[test]
fn an_empty_ship_goes_when_the_far_side_calls() {
    let mut l = pair(2);
    l.advance(600_000);
    assert_eq!(l.voyage(A).unwrap().left_ms, None);
    l.deliver(B, 3, 10);
    l.advance(120_000);
    assert_eq!(l.collect(A, 3, 99), 10);
}

#[test]
fn a_full_yard_holds_the_ship_and_loses_nothing() {
    let mut l = pair(8);
    let mut sent = 0;
    for _ in 0..200 {
        sent += l.deliver(A, 5, YARD);
        l.advance(10_000);
    }
    assert_eq!(l.yards(B).unwrap().1[&5], YARD);
    assert_eq!(l.voyage(B).unwrap().from, B);
    assert_eq!(all(&l), sent);
    assert_eq!(l.collect(B, 5, YARD), YARD);
    l.advance(60_000);
    assert!(!l.yards(B).unwrap().1.is_empty());
    assert_eq!(all(&l) + YARD, sent);
}

#[test]
fn steps_and_saving_do_not_change_the_result() {
    let start = || {
        let mut l = pair(3);
        for item in 0..5 {
            l.deliver(A, item, 700 + u64::from(item));
            l.deliver(B, item + 10, 90);
        }
        l
    };
    let mut whole = start();
    whole.advance(301_170);
    let mut steps = start();
    for ms in [17, 33, 50, 1, 999].into_iter().cycle().take(5 * 273) {
        steps.advance(ms);
        steps = Lanes::load(&steps.save()).unwrap();
    }
    steps.advance(301_170 - 273 * 1_100);
    assert_eq!(whole, steps);
}

#[test]
fn removing_a_port_hands_back_everything() {
    let mut l = pair(1);
    l.deliver(A, 7, BOX * 2);
    l.deliver(B, 8, 5);
    l.advance(5_000);
    assert_eq!(l.voyage(A).unwrap().loaded, BOX);
    let back = l.remove_port(A);
    assert_eq!(back[&7], BOX * 2);
    assert_eq!((l.partner(B), l.voyage(B)), (None, None));
    assert_eq!(l.remove_port(B)[&8], 5);
}

#[test]
fn bad_links_and_bad_saves_are_refused() {
    let mut l = pair(1);
    let far = [0, 0, 900];
    assert_eq!(l.link(A, far), Err(LinkError::NotAPort));
    l.set_port(far, 1);
    l.set_port([10, 0, 900], 1);
    assert_eq!(l.link(A, far), Err(LinkError::Taken));
    assert_eq!(l.link(far, far), Err(LinkError::TooClose));
    assert_eq!(l.link(far, [10, 0, 900]), Err(LinkError::TooClose));
    let bytes = l.save();
    assert_eq!(Lanes::load(&bytes).as_ref(), Ok(&l));
    for cut in 0..bytes.len() {
        assert!(Lanes::load(&bytes[..cut]).is_err());
    }
}
