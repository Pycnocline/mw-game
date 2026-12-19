use mw_session::*;
use ResumePlan::*;
use SessionError::*;
const P: PlayerId = PlayerId(7);
const ID: OpId = OpId(5);
const H: Digest = Digest(1);

fn active(cap: usize) -> Server {
    let mut s = Server::new(Config {
        log_cap: cap,
        ..Config::default()
    });
    s.secure_verified(P);
    s.authenticated(P, 1).unwrap();
    s
}

#[test]
fn ready_only_after_both_gates() {
    let mut s = Server::new(Config::default());
    let before = s.operations().to_bytes();
    assert_eq!(s.authenticated(P, 1), Err(NotSecure));
    assert_eq!(s.submit(P, ID, H), Err(Gate::NotReady(Phase::Connecting)));
    s.secure_verified(P);
    assert_eq!(s.submit(P, ID, H), Err(Gate::NotReady(Phase::SecureOk)));
    assert_eq!(s.operations().to_bytes(), before);
    s.authenticated(P, 1).unwrap();
    assert_eq!(s.authenticated(P, 2), Err(AlreadyActive));
    assert_eq!(s.submit(P, ID, H), Ok(Admit::New));
    s.disconnected(P, 1);
    assert!(s.submit(P, ID, H).is_err());
    assert!(s.ack(P, ID).is_err());
    s.commit(P, ID, vec![1]).unwrap();
    s.resume(P, 1, 0, 2, 0).unwrap();
    assert_eq!(
        s.submit(P, ID, H),
        Ok(Admit::Replay(Receipt::from(&[1][..])))
    );
}

#[test]
fn choose_delta_or_snapshot() {
    let mut s = active(20);
    for i in 1..=120 {
        s.world_advanced(i, 50)
    }
    let full = |reason| Full {
        version: 120,
        reason,
    };
    for (from, budget, plan) in [
        (120, 0, UpToDate),
        (110, 600, Deltas { from: 110, to: 120 }),
        (110, 500, Deltas { from: 110, to: 120 }),
        (110, 400, full(FullReason::SnapshotSmaller)),
        (99, 5000, full(FullReason::TooOld)),
        (121, 5000, full(FullReason::FromFuture)),
        (100, 5000, Deltas { from: 100, to: 120 }),
    ] {
        s.disconnected(P, 42);
        assert_eq!(s.resume(P, 1, from, 42, budget), Ok(plan));
    }
}

#[test]
fn discontinuity_and_overflow() {
    let mut s = active(3);
    s.disconnected(P, 0);
    s.world_advanced(1, 1);
    s.world_advanced(3, u64::MAX);
    s.world_advanced(4, 1);
    s.world_advanced(4, 0);
    assert_eq!(
        s.resume(P, 1, 1, 1, u64::MAX),
        Ok(Full {
            version: 4,
            reason: FullReason::TooOld
        })
    );
    s.disconnected(P, 1);
    assert_eq!(
        s.resume(P, 1, 2, 1, u64::MAX),
        Ok(Full {
            version: 4,
            reason: FullReason::SnapshotSmaller
        })
    );
    let mut s = active(0);
    s.disconnected(P, 1);
    s.world_advanced(1, 1);
    assert_eq!(
        s.resume(P, 1, 0, 1, 1),
        Ok(Full {
            version: 1,
            reason: FullReason::TooOld
        })
    );
}

#[test]
fn expiry_preserves_receipts() {
    let mut s = active(5);
    assert_eq!(s.submit(P, ID, H), Ok(Admit::New));
    s.commit(P, ID, vec![3]).unwrap();
    s.disconnected(P, 1000);
    s.secure_verified(P);
    assert_eq!(s.authenticated(P, 2), Err(AlreadyActive));
    assert_eq!(s.resume(P, 1, 0, 999, 0), Err(TimeReversed));
    assert_eq!(s.resume(P, 2, 0, 1010, 0), Err(BadToken));
    assert_eq!(s.resume(P, 1, 0, 120999, 0), Ok(UpToDate));
    assert_eq!(s.resume(P, 1, 0, 121000, 0), Err(AlreadyActive));
    let t = 121000;
    s.disconnected(P, t);
    s.disconnected(P, t + 1);
    assert_eq!(s.resume(P, 1, 0, t + 120000, 0), Err(Expired));
    assert_eq!(s.phase(P), Phase::Closed);
    s.secure_verified(P);
    s.authenticated(P, 2).unwrap();
    assert_eq!(
        s.submit(P, ID, H),
        Ok(Admit::Replay(Receipt::from(&[3][..])))
    );
}

#[test]
fn resend_original_bytes_and_ids() {
    let mut b = Outbox::new();
    for i in 1..=8 {
        let (id, d) = b.submit(vec![i]).unwrap();
        assert_eq!(id, OpId(i as u64));
        assert_eq!(d, digest(&[i]));
        if i < 7 {
            b.on_result(id)
        }
    }
    b.pause();
    assert_eq!(b.submit(vec![9]), Err(Paused));
    let msg = |i: u8| (OpId(i as u64), digest(&[i]), vec![i]);
    assert_eq!(b.resume(), vec![msg(7), msg(8)]);
    b.on_result(OpId(7));
    assert_eq!(b.ack_upto(), OpId(7));
    assert_eq!(b.resume(), vec![msg(8)]);
    b.submit(vec![9]).unwrap();
    b.on_result(OpId(9));
    assert_eq!(b.ack_upto(), OpId(7));
    b.on_result(OpId(8));
    assert_eq!(b.ack_upto(), OpId(9));
}

#[test]
fn monotone_view() {
    use ViewAction::*;
    let mut w = WorldView { applied: 120 };
    assert_eq!(w.on_snapshot(118), Stale);
    assert_eq!(w.on_snapshot(120), Duplicate);
    assert_eq!(w.on_snapshot(125), Apply);
    assert_eq!(w.on_delta(120, 122), Duplicate);
    assert_eq!(w.on_delta(125, 127), Apply);
    assert_eq!(w.on_delta(130, 132), Gap);
    assert_eq!(w.on_delta(125, 129), Gap);
    assert_eq!(w.applied, 127);
}
