use mw_console::*;

#[test]
fn replay_conflict_and_expired_floor() {
    use LedgerCheck::*;
    let mut l = Ledger::new();
    assert_eq!(l.check(1, 7, 0xaa), New);
    l.commit(1, 7, 0xaa, b"ok".to_vec(), 1000);
    assert_eq!(l.check(1, 7, 0xaa), Replay(b"ok".to_vec()));
    assert_eq!(l.check(1, 7, 0xbb), Conflict);
    l.commit(1, 7, 0xbb, b"later".to_vec(), 5000);
    l.prune(604800999);
    assert_eq!(l.check(1, 7, 0xaa), Replay(b"ok".to_vec()));
    l.prune(604801001);
    assert_eq!(l.check(1, 7, 0xaa), Expired);
    assert_eq!(l.check(1, 3, 0xaa), Expired);
    assert_eq!(l.check(1, 8, 0xaa), New);
    assert_eq!(l.check(2, 7, 0xaa), New);
    l.commit(1, 7, 0xaa, b"new".to_vec(), 604801002);
    assert_eq!(l.check(1, 7, 0xaa), Expired);
    assert_eq!(Ledger::decode(&l.encode()), Ok(l));
}

#[test]
fn live_reply_survives_out_of_order_arrival() {
    use LedgerCheck::*;
    let mut l = Ledger::new();
    l.commit(1, 8, 0x01, vec![1], 0);
    l.commit(1, 7, 0x02, vec![2], 1000);
    l.prune(RETENTION_MS);
    assert_eq!(l.check(1, 7, 0x02), Replay(vec![2]));
    assert_eq!(l.check(1, 8, 0x01), Expired);
    let mut restored = Ledger::decode(&l.encode()).unwrap();
    restored.prune(RETENTION_MS + 1000);
    assert_eq!(restored.check(1, 7, 0x02), Expired);
}

#[test]
fn token_bucket_fraction_and_burst() {
    let mut l = Limiter::new(30, 30);
    for _ in 0..30 {
        assert_eq!(l.try_take(0), Ok(()));
    }
    let retry = |retry_after_ms| Err(RateLimited { retry_after_ms });
    assert_eq!(l.try_take(0), retry(2000));
    assert_eq!(l.try_take(1999), retry(1));
    let mut l = Limiter::decode(&l.encode()).unwrap();
    assert_eq!(l.try_take(2000), Ok(()));
    assert_eq!(l.try_take(2000), retry(2000));
    for _ in 0..30 {
        assert_eq!(l.try_take(602000), Ok(()));
    }
    assert_eq!(l.try_take(602000), retry(2000));
    let mut f = Limiter::new(7, 1);
    f.try_take(0).unwrap();
    for n in 0..8572 {
        assert_eq!(f.try_take(n), retry(8572 - n));
    }
    f.try_take(8572).unwrap();
    assert_eq!(f.try_take(0), retry(17144));
    assert_eq!(f.try_take(8572), retry(8572));
    assert_eq!(Limiter::new(1, 0).try_take(1), retry(u64::MAX));
    let mut frozen = Limiter::new(0, 1);
    frozen.try_take(0).unwrap();
    assert_eq!(frozen.try_take(u64::MAX), retry(u64::MAX));
}

#[test]
fn daily_budget_aligned_and_no_rewind() {
    let mut b = Budget::new(2000, 86400000);
    for _ in 0..2000 {
        b.try_take(1).unwrap();
    }
    assert_eq!(b.try_take(86399999), Err(BudgetExhausted));
    let mut b = Budget::decode(&b.encode()).unwrap();
    b.try_take(86400000).unwrap();
    assert_eq!(b.try_take(1), Err(BudgetExhausted));
    assert_eq!(Budget::new(1, 0).try_take(0), Err(BudgetExhausted));
}

#[test]
fn device_bound_single_use_tickets() {
    use TicketError::*;
    let mut t = Tickets::new();
    t.issue(0x5151, 1, 0xab, 0);
    t.issue(0x5151, 2, 0xab, 1);
    assert_eq!(t.redeem(0x5151, 2, 0xab, 10), Err(Mismatch));
    assert_eq!(t.redeem(0x5151, 1, 0xac, 20), Err(Mismatch));
    let mut t = Tickets::decode(&t.encode()).unwrap();
    assert_eq!(t.redeem(0x5151, 1, 0xab, 59999), Ok(()));
    assert_eq!(t.redeem(0x5151, 1, 0xab, 59999), Err(Unknown));
    t.issue(0x5252, 1, 0xab, 0);
    assert_eq!(t.redeem(0x5252, 1, 0xab, 60000), Err(Expired));
    t.issue(0x5353, 1, 0xab, 100);
    assert_eq!(t.redeem(0x5353, 1, 0xab, 99), Err(Unknown));
    t.prune(60100);
    assert_eq!(t.redeem(0x5353, 1, 0xab, 60101), Err(Unknown));
}

#[test]
fn versioned_snapshots_reject_damage_and_cross_type_loads() {
    macro_rules! roundtrip {
        ($value:expr,$ty:ty) => {{
            let mut b = $value.encode();
            assert_eq!(b[0], 1);
            assert_eq!(<$ty>::decode(&b).unwrap(), $value);
            for i in 0..b.len() {
                assert_eq!(<$ty>::decode(&b[..i]), Err(DecodeError));
                b[i] ^= 1;
                assert_eq!(<$ty>::decode(&b), Err(DecodeError));
                b[i] ^= 1;
            }
            b.push(0);
            assert_eq!(<$ty>::decode(&b), Err(DecodeError));
        }};
    }
    let mut t = Tickets::new();
    t.issue(1, 2, 3, 400);
    let mut l = Ledger::new();
    l.commit(1, 2, 3, vec![0, 255], 40);
    roundtrip!(t, Tickets);
    roundtrip!(l, Ledger);
    roundtrip!(Budget::new(1, 500), Budget);
    roundtrip!(Limiter::new(1, 20), Limiter);
    assert_eq!(
        RoleTable::decode(&Tickets::new().encode()),
        Err(DecodeError)
    );
}
