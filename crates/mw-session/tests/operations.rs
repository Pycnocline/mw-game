use mw_session::*;
const P: PlayerId = PlayerId(1);
const H: Digest = Digest(10);

fn finish(t: &mut OpTable, n: u64) {
    assert_eq!(t.admit(P, OpId(n), H), Admit::New);
    t.commit(P, OpId(n), n.to_le_bytes().to_vec()).unwrap();
}

#[test]
fn retry_conflict_and_isolation() {
    assert_eq!(digest(b"hello"), Digest(0xa430d84680aabd0b));
    let mut server = Server::new(Config::default());
    for p in [P, PlayerId(2)] {
        server.secure_verified(p);
        server.authenticated(p, 9).unwrap();
    }
    let mut stock = 10;
    let mut executions = 0;
    let id = OpId(5);
    let h = digest(b"take:3");
    for _ in 0..2 {
        match server.submit(P, id, h).unwrap() {
            Admit::New => {
                stock -= 3;
                executions += 1;
                server.commit(P, id, b"ok:3".to_vec()).unwrap();
            }
            Admit::Replay(v) => assert_eq!(v.to_bytes(), b"ok:3"),
            other => panic!("{other:?}"),
        }
    }
    let saved = server.operations().to_bytes();
    assert_eq!(server.submit(P, id, digest(b"take:4")), Ok(Admit::Conflict));
    assert_eq!((stock, executions), (7, 1));
    assert_eq!(saved, server.operations().to_bytes());
    assert_eq!(server.submit(PlayerId(2), id, h), Ok(Admit::New));
}

#[test]
fn pending_abort_and_zero() {
    let mut t = OpTable::default();
    let fresh = t.to_bytes();
    assert_eq!(t.admit(P, OpId(0), H), Admit::Invalid);
    let op = OpId(6);
    assert_eq!(t.admit(P, op, H), Admit::New);
    assert_eq!(t.admit(P, op, H), Admit::InFlight);
    assert_eq!(t.admit(P, op, Digest(11)), Admit::Conflict);
    assert_eq!(t.to_bytes(), fresh);
    t.abort(P, op);
    assert_eq!(t.commit(P, op, vec![]), Err(SessionError::NotInFlight));
    finish(&mut t, 6);
    assert_eq!(
        t.admit(P, op, H),
        Admit::Replay(Receipt::from(&6u64.to_le_bytes()[..]))
    );
}

#[test]
fn window_and_ack() {
    for (window, ack, floor) in [(3, 0, 2), (8, 3, 4), (0, 0, 5)] {
        let mut t = OpTable::new(window);
        for n in 1..=4 {
            finish(&mut t, n)
        }
        t.ack(P, OpId(ack));
        t.ack(P, OpId(1));
        let mut t = OpTable::from_bytes(&t.to_bytes(), window).unwrap();
        assert_eq!(t.floor(P), OpId(floor));
        assert_eq!(
            t.admit(P, OpId(floor - 1), Digest(42)),
            Admit::Stale { floor: OpId(floor) }
        );
        if floor <= 4 {
            assert_eq!(
                t.admit(P, OpId(floor), H),
                Admit::Replay(Receipt::from(&floor.to_le_bytes()[..]))
            )
        }
    }
}
#[test]
fn late_commit_and_exhausted_prefix() {
    let mut t = OpTable::new(1);
    assert_eq!(t.admit(P, OpId(1), H), Admit::New);
    finish(&mut t, 2);
    finish(&mut t, 3);
    t.commit(P, OpId(1), vec![9]).unwrap();
    assert_eq!(t.floor(P), OpId(3));
    t.ack(P, OpId(u64::MAX));
    let mut t = OpTable::from_bytes(&t.to_bytes(), 128).unwrap();
    assert!(matches!(t.admit(P, OpId(u64::MAX), H), Admit::Stale { .. }));
}

#[test]
fn restart_and_canonical_order() {
    let mut a = OpTable::new(3);
    let mut b = OpTable::new(3);
    for n in [2, 1] {
        finish(&mut a, n)
    }
    for n in [1, 2] {
        finish(&mut b, n)
    }
    assert_eq!(a.admit(P, OpId(3), H), Admit::New);
    assert_eq!(a.to_bytes(), b.to_bytes());
    let mut c = OpTable::from_bytes(&a.to_bytes(), 3).unwrap();
    assert_eq!(
        c.admit(P, OpId(1), H),
        Admit::Replay(Receipt::from(&1u64.to_le_bytes()[..]))
    );
    finish(&mut c, 3);
    let narrowed = OpTable::from_bytes(&c.to_bytes(), 1).unwrap();
    assert_eq!(narrowed.floor(P), OpId(3));
    let mut host = Server::restore(Config::default(), &c.to_bytes()).unwrap();
    assert_eq!(host.phase(P), Phase::Connecting);
    host.secure_verified(P);
    host.authenticated(P, 17).unwrap();
    assert_eq!(
        host.submit(P, OpId(3), H),
        Ok(Admit::Replay(Receipt::from(&3u64.to_le_bytes()[..])))
    );
}
