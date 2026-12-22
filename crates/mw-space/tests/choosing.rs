//! 选空间的规则。
use mw_space::{choose, Candidate, Hold};

const RING: Hold = Hold::Field {
    enter: 12.0,
    leave: 16.0,
};
const CAR: Hold = Hold::Touch { leave: 3.0 };

fn near(id: u32, distance: f64, hold: Hold) -> Candidate<u32> {
    Candidate {
        id,
        distance,
        hold,
        priority: 0,
        touched: false,
    }
}

#[test]
fn a_field_takes_hold_near_and_lets_go_far() {
    assert_eq!(choose(None, false, &[near(1, 13.0, RING)]), None);
    assert_eq!(choose(None, false, &[near(1, 11.0, RING)]), Some(1));
    assert_eq!(choose(Some(1), false, &[near(1, 15.0, RING)]), Some(1));
    assert_eq!(choose(Some(1), false, &[near(1, 16.0, RING)]), None);
}

#[test]
fn standing_people_are_never_taken() {
    let passing = Candidate {
        priority: 9,
        ..near(2, 1.0, RING)
    };
    assert_eq!(choose(None, true, &[passing]), None);
    assert_eq!(
        choose(Some(1), true, &[near(1, 0.0, RING), passing]),
        Some(1)
    );
    // 脚下的空间没了就不算站稳。
    assert_eq!(choose(Some(1), true, &[passing]), Some(2));
}

#[test]
fn vehicles_need_a_landing() {
    assert_eq!(choose(None, false, &[near(7, 0.5, CAR)]), None);
    let landed = Candidate {
        touched: true,
        ..near(7, 0.0, CAR)
    };
    assert_eq!(choose(None, false, &[landed]), Some(7));
    assert_eq!(
        choose(Some(7), false, &[near(7, 1.2, CAR)]),
        Some(7),
        "车上起跳"
    );
    assert_eq!(choose(Some(7), false, &[near(7, 3.5, CAR)]), None);
    // 环上的载具：落到车上跟车，跳下来回到环。
    let ring = near(1, 1.0, RING);
    assert_eq!(choose(Some(1), false, &[ring, landed]), Some(7));
    assert_eq!(choose(Some(7), false, &[ring, near(7, 3.5, CAR)]), Some(1));
}

#[test]
fn overlaps_pick_one_and_do_not_flicker() {
    let (a, b) = (near(1, 11.0, RING), near(2, 10.0, RING));
    assert_eq!(choose(None, false, &[a, b]), Some(2));
    assert_eq!(choose(None, false, &[b, a]), Some(2));
    assert_eq!(
        choose(Some(1), false, &[a, b]),
        Some(1),
        "同级不因远近换来换去"
    );
    let strong = Candidate { priority: 1, ..b };
    assert_eq!(choose(Some(1), false, &[a, strong]), Some(2));
}

#[test]
fn a_space_that_never_holds_people_is_not_chosen_even_when_touched() {
    let wheel = Candidate {
        id: 9,
        distance: 0.0,
        hold: Hold::Never,
        priority: 9,
        touched: true,
    };
    assert_eq!(choose(None, false, &[wheel]), None);
    assert_eq!(choose(Some(9), false, &[wheel]), None);
}
