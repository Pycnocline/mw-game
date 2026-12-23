use mw_coord::Coord;
use mw_vault::access::{Acl, Perm};
use mw_vault::pocket::{Ctx, Gate, Pocket, PocketError, BATTERY_FULL};
use mw_vault::wireless::{covered, AccessPoint};

fn ap(net: u32, area: u32, at: [Coord; 3], boosters: u8) -> AccessPoint {
    AccessPoint {
        net,
        area,
        at,
        boosters,
        online: true,
    }
}

#[test]
fn coverage_compares_squared_distance() {
    let p = ap(1, 0, [0, 64, 0], 1);
    assert_eq!(p.radius(), 24);
    assert!(p.covers(0, [20, 64, 13]), "569 < 576");
    assert!(!p.covers(0, [20, 64, 14]), "596 > 576");
    assert_eq!(ap(1, 0, [0, 0, 0], 9).radius(), 48, "four boosters at most");
    assert_eq!(ap(1, 0, [0, 0, 0], 0).radius(), 16);
}

#[test]
fn several_points_one_network_and_areas_do_not_mix() {
    let pts = [ap(1, 0, [0, 64, 0], 1), ap(1, 0, [40, 64, 0], 0)];
    assert!(
        covered(&pts, 1, 0, [30, 64, 10]),
        "far from the first, inside the second"
    );
    assert!(!covered(&pts, 2, 0, [30, 64, 10]), "another network");
    assert!(
        !covered(&pts, 1, 1, [30, 64, 10]),
        "another area, even one block away"
    );
    let mut off = pts;
    off[1].online = false;
    assert!(
        !covered(&off, 1, 0, [30, 64, 10]),
        "an offline point covers nothing"
    );
}

fn setup() -> (Acl, Vec<AccessPoint>) {
    let mut acl = Acl::new(1);
    acl.set(1, 2, Perm::VIEW.or(Perm::EXTRACT));
    (acl, vec![ap(7, 0, [0, 64, 0], 0)])
}

fn ctx<'a>(holder: u64, pos: [Coord; 3], acl: &'a Acl, pts: &'a [AccessPoint]) -> Ctx<'a> {
    Ctx {
        holder,
        area: 0,
        pos,
        acl,
        points: pts,
    }
}

#[test]
fn power_use_is_fixed_per_action_not_per_distance() {
    let (acl, pts) = setup();
    let mut p = Pocket::new();
    p.bind(7, 1);
    let c = ctx(1, [10, 64, 0], &acl, &pts);
    assert_eq!(p.open(&c), Ok(7));
    for op in 0..30 {
        assert_eq!(p.gate(op, op, Perm::EXTRACT, &c), Ok(Gate::Proceed));
        p.commit(op, op, 1);
    }
    assert_eq!(p.gate(99, 99, Perm::CRAFT, &c), Ok(Gate::Proceed));
    p.commit(99, 99, 1);
    assert_eq!(p.battery, BATTERY_FULL - (10 + 30 * 2 + 2), "1,928 left");
}

#[test]
fn leaving_coverage_blocks_the_action_and_nothing_is_charged() {
    let (acl, pts) = setup();
    let mut p = Pocket::new();
    p.bind(7, 1);
    assert!(p.open(&ctx(1, [5, 64, 0], &acl, &pts)).is_ok());
    let far = ctx(1, [100, 64, 0], &acl, &pts);
    assert_eq!(
        p.gate(1, 1, Perm::CRAFT, &far),
        Err(PocketError::OutOfRange)
    );
    assert_eq!(p.battery, BATTERY_FULL - 10);
    let near = ctx(1, [5, 64, 0], &acl, &pts);
    assert_eq!(p.gate(1, 1, Perm::CRAFT, &near), Ok(Gate::Proceed));
}

#[test]
fn permissions_are_the_intersection_of_binder_and_holder() {
    let (mut acl, pts) = setup();
    let mut p = Pocket::new();
    p.bind(7, 1);
    // A holder without rights cannot open it, even though the binder owns the network.
    assert_eq!(
        p.open(&ctx(9, [1, 64, 0], &acl, &pts)),
        Err(PocketError::Permission)
    );
    // A reader holding the owner's terminal cannot borrow write rights.
    let c = ctx(2, [1, 64, 0], &acl, &pts);
    assert!(p.open(&c).is_ok());
    assert_eq!(p.gate(1, 1, Perm::INSERT, &c), Err(PocketError::Permission));
    // An unbound terminal opens nothing; a reader whose rights are withdrawn is locked out.
    assert_eq!(
        Pocket::new().open(&ctx(1, [1, 64, 0], &acl, &pts)),
        Err(PocketError::Unbound)
    );
    acl.set(1, 2, Perm::NONE);
    assert_eq!(
        p.open(&ctx(2, [1, 64, 0], &acl, &pts)),
        Err(PocketError::Permission)
    );
}

#[test]
fn battery_limits_and_replays() {
    let (acl, pts) = setup();
    let c = ctx(1, [1, 64, 0], &acl, &pts);
    let mut p = Pocket::new();
    p.bind(7, 1);
    p.battery = 9;
    assert_eq!(p.open(&c), Err(PocketError::Battery));
    p.battery = 11;
    assert!(p.open(&c).is_ok());
    assert_eq!(p.battery, 1);
    assert_eq!(
        p.gate(1, 5, Perm::VIEW, &c),
        Err(PocketError::Battery),
        "viewing is free but an action needs 2"
    );
    p.battery = 12;
    p.open(&c).unwrap();
    assert_eq!(p.battery, 2);
    assert_eq!(p.gate(2, 8, Perm::CRAFT, &c), Ok(Gate::Proceed));
    p.commit(2, 8, 42);
    assert_eq!(p.battery, 0);
    // The reply was lost: resending the same operation returns the original result for free.
    assert_eq!(p.gate(2, 8, Perm::CRAFT, &c), Ok(Gate::Replay(42)));
    p.commit(2, 8, 42);
    assert_eq!(p.battery, 0, "no second charge");
    assert_eq!(
        p.gate(2, 9, Perm::CRAFT, &c),
        Err(PocketError::Mismatch),
        "same number, other parameters"
    );
}

#[test]
fn a_stale_replay_still_needs_current_access() {
    let (mut acl, pts) = setup();
    let c1 = ctx(2, [1, 64, 0], &acl, &pts);
    let mut p = Pocket::new();
    p.bind(7, 2);
    p.gate(1, 1, Perm::EXTRACT, &c1).unwrap();
    p.commit(1, 1, 3);
    acl.set(1, 2, Perm::NONE);
    let c2 = ctx(2, [1, 64, 0], &acl, &pts);
    assert_eq!(
        p.gate(1, 1, Perm::EXTRACT, &c2),
        Err(PocketError::Permission)
    );
    acl.set(1, 2, Perm::EXTRACT);
    let c3 = ctx(2, [1, 64, 0], &acl, &pts);
    assert_eq!(p.gate(1, 1, Perm::EXTRACT, &c3), Ok(Gate::Replay(3)));
}
