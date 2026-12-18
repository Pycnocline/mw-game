use mw_board::*;
use BoardEvent::*;

fn setup(due: Option<u64>) -> Board {
    let mut b = Board::new();
    b.post(1, 1, "steel_plate", 500, "", due, 0).unwrap();
    b.drain_events();
    b
}

#[test]
fn inactivity_from_latest_progress() {
    let mut b = setup(None);
    b.claim(1, 2, 0).unwrap();
    b.tick(172799999);
    assert_eq!(b.get(1).unwrap().state, ReqState::Claimed);
    b.tick(172800000);
    assert_eq!(b.get(1).unwrap().state, ReqState::Open);
    assert_eq!(b.get(1).unwrap().claimed_by, None);
    assert_eq!(
        b.drain_events(),
        [Claimed { id: 1, by: 2 }, ClaimTimeout { id: 1 }]
    );
    let mut b = setup(None);
    b.claim(1, 2, 0).unwrap();
    b.deposit(1, 100, 300).unwrap();
    b.deposit(1, 100, 500).unwrap();
    assert_eq!(b.deposit(1, 0, 501), Err(BoardError::BadArgument));
    b.tick(172800499);
    assert_eq!(b.get(1).unwrap().state, ReqState::Claimed);
    b.tick(172800500);
    assert_eq!(b.get(1).unwrap().state, ReqState::Open);
    assert_eq!(b.get(1).unwrap().filled, 200);
    b.claim(1, 3, 200000000).unwrap();
    b.tick(372799999);
    assert_eq!(b.get(1).unwrap().state, ReqState::Claimed);
}

#[test]
fn auto_close_exact_boundary() {
    let mut b = setup(Some(101));
    b.deposit(1, 500, 100).unwrap();
    b.tick(86400099);
    assert_eq!(b.get(1).unwrap().state, ReqState::Delivered);
    b.tick(86400100);
    assert_eq!(b.get(1).unwrap().state, ReqState::Closed);
    assert_eq!(
        b.drain_events(),
        [
            Filled { id: 1, total: 500 },
            Delivered { id: 1 },
            Closed { id: 1, auto: true }
        ]
    );
    b.tick(u64::MAX);
    assert!(b.drain_events().is_empty());
}

#[test]
fn due_is_inclusive_and_claim_suspends_expiry() {
    let mut b = setup(Some(1000));
    b.tick(1000);
    assert_eq!(b.get(1).unwrap().state, ReqState::Open);
    b.tick(1001);
    assert_eq!(b.get(1).unwrap().state, ReqState::Expired);
    assert_eq!(b.drain_events(), [Expired { id: 1 }]);
    let mut b = setup(Some(1000));
    b.claim(1, 2, 1000).unwrap();
    b.tick(1001);
    assert_eq!(b.get(1).unwrap().state, ReqState::Claimed);
    b.tick(CLAIM_TIMEOUT_MS + 1000);
    assert_eq!(
        b.drain_events(),
        [
            Claimed { id: 1, by: 2 },
            ClaimTimeout { id: 1 },
            Expired { id: 1 }
        ]
    );
    let mut b = setup(Some(u64::MAX));
    b.tick(u64::MAX);
    assert_eq!(b.get(1).unwrap().state, ReqState::Open);
}

#[test]
fn chronological_ties_identical_on_large_jump() {
    let mut b = setup(None);
    b.post(1, 1, "x", 1, "", Some(199), 0).unwrap();
    b.post(1, 1, "y", 2, "", Some(199), 0).unwrap();
    b.claim(1, 3, 0).unwrap();
    b.post(1, 1, "z", 1, "", None, 0).unwrap();
    b.deposit(4, 1, 1).unwrap();
    b.drain_events();
    let mut segmented = b.clone();
    for t in [199, 200, 500, 86400001, 172800000, 200000000] {
        segmented.tick(t);
    }
    b.tick(200000000);
    assert_eq!(segmented, b);
    assert_eq!(
        b.drain_events(),
        [
            Expired { id: 2 },
            Expired { id: 3 },
            Closed { id: 4, auto: true },
            ClaimTimeout { id: 1 }
        ]
    );
}
