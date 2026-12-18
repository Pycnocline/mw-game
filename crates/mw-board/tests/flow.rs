use mw_board::*;
use BoardError::*;

const A: u64 = 10;
const B: u64 = 11;
const C: u64 = 12;

fn posted(due: Option<u64>) -> Board {
    let mut b = Board::new();
    assert_eq!(
        b.post(1, A, "steel_plate", 500, "东库需求箱", due, 0),
        Ok(1)
    );
    b
}

#[test]
fn two_deposits_then_author_confirmation() {
    use BoardEvent::*;
    let mut b = posted(Some(259200000));
    assert_eq!(b.get(1).unwrap().state, ReqState::Open);
    b.claim(1, B, 5).unwrap();
    b.deposit(1, 300, 100).unwrap();
    let r = b.get(1).unwrap();
    assert_eq!(
        (r.state, r.filled, r.claimed_by, r.last_progress_ms),
        (ReqState::Claimed, 300, Some(B), 100)
    );
    b.deposit(1, 200, 200).unwrap();
    let r = b.get(1).unwrap();
    assert_eq!(
        (r.state, r.filled, r.delivered_ms),
        (ReqState::Delivered, 500, Some(200))
    );
    b.close(1, A, 201).unwrap();
    assert_eq!(b.get(1).unwrap().state, ReqState::Closed);
    let expected = [
        Posted { id: 1 },
        Claimed { id: 1, by: B },
        Filled { id: 1, total: 300 },
        Filled { id: 1, total: 500 },
        Delivered { id: 1 },
        Closed { id: 1, auto: false },
    ];
    assert_eq!(b.drain_events(), expected);
    assert!(b.drain_events().is_empty());
    assert_eq!(b.history(1).map(|h| h.event).collect::<Vec<_>>(), expected);
    b.tick(u64::MAX);
    assert!(b.drain_events().is_empty());
}

#[test]
fn claim_conflicts_and_simultaneous_order() {
    let mut b = posted(None);
    b.claim(1, B, 100).unwrap();
    let before = b.clone();
    assert_eq!(b.claim(1, C, 100), Err(AlreadyClaimed));
    assert_eq!(b, before);
    b.unclaim(1, B, 200).unwrap();
    assert_eq!(b.get(1).unwrap().claimed_by, None);
    assert_eq!(
        b.claim_simultaneous(1, &[C, B], 300),
        [(B, Ok(())), (C, Err(AlreadyClaimed))]
    );
    assert_eq!(b.get(1).unwrap().claimed_by, Some(B));
}

#[test]
fn excess_deposit_and_no_double_delivery() {
    let mut b = posted(None);
    b.deposit(1, 600, 2).unwrap();
    let r = b.get(1).unwrap().clone();
    assert_eq!((r.state, r.filled), (ReqState::Delivered, 600));
    assert_eq!(b.deposit(1, 300, 3), Err(Finished));
    assert_eq!(b.get(1), Some(&r));
    assert_eq!(b.cancel(1, A, 3), Err(Finished));
    let mut b = posted(None);
    b.claim(1, B, 0).unwrap();
    b.deposit(1, 300, 1).unwrap();
    b.unclaim(1, B, 2).unwrap();
    assert_eq!(b.deposit(1, u64::MAX, 3), Err(BadArgument));
    assert_eq!(b.get(1).unwrap().filled, 300);
    b.deposit(1, 200, 4).unwrap();
    assert_eq!(b.get(1).unwrap().state, ReqState::Delivered);
}

#[test]
fn author_claimer_and_transition_guards() {
    let mut b = posted(None);
    assert_eq!(b.claim(99, B, 0), Err(NoSuchRequest));
    assert_eq!(b.close(1, C, 1), Err(NotAuthor));
    assert_eq!(b.cancel(1, B, 2), Err(NotAuthor));
    assert_eq!(b.close(1, A, 3), Err(NotOpen));
    b.claim(1, B, 4).unwrap();
    assert_eq!(b.unclaim(1, C, 4), Err(NotClaimer));
    b.cancel(1, A, 5).unwrap();
    assert_eq!(b.get(1).unwrap().state, ReqState::Cancelled);
    assert_eq!(b.deposit(1, 300, 6), Err(Finished));
    let mut b = posted(None);
    b.deposit(1, 500, 1).unwrap();
    assert_eq!(b.close(1, B, 1), Err(NotAuthor));
}

#[test]
fn message_order_byte_limits_and_team_list() {
    let mut b = posted(None);
    assert_eq!(b.say(1, A, "甲", 100), Ok(1));
    assert_eq!(b.say(1, B, "乙", 100), Ok(2));
    assert_eq!(b.say(1, C, "丙", 90), Ok(3));
    assert_eq!(
        b.thread(1).iter().map(|m| m.author).collect::<Vec<_>>(),
        [C, A, B]
    );
    assert_eq!(b.say(1, A, &"x".repeat(281), 200), Err(BadArgument));
    assert_eq!(b.say(1, A, &"留言".repeat(47), 200), Err(BadArgument));
    assert_eq!(b.say(1, A, &"x".repeat(280), 201), Ok(4));
    assert_eq!(b.say(99, A, "甲", 100), Err(NoSuchRequest));
    assert_eq!(b.post(1, A, "x", 0, "", None, 202), Err(BadArgument));
    assert_eq!(
        b.post(1, A, "x", 1, &"需".repeat(67), None, 202),
        Err(BadArgument)
    );
    assert_eq!(b.post(2, C, "x", 1, &"a".repeat(200), None, 202), Ok(2));
    assert_eq!(b.post(1, B, "x", 1, "", None, 202), Ok(3));
    assert_eq!(b.list(1).iter().map(|r| r.id).collect::<Vec<_>>(), [1, 3]);
    assert!(b.thread(2).is_empty());
}
