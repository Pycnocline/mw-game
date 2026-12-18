use mw_console_alerts::*;
fn rule(id: u32) -> Rule {
    Rule {
        id,
        kind: 1,
        cmp: Cmp::Ge,
        threshold: 1,
        hold_ms: 30_000,
        clear_ms: 10_000,
        severity: Severity::Warn,
    }
}
fn sample(e: &mut Evaluator, t: u64, x: i64) {
    e.feed(7, 9, 1, t, x).unwrap();
}
#[test]
fn debounce_both_edges() {
    let mut e = Evaluator::new(vec![rule(1)]);
    sample(&mut e, 0, 5);
    assert!(e.poll(29_999).is_empty());
    let fired = Alert {
        key: Key {
            rule: 1,
            base: 7,
            subject: 9,
        },
        kind: AlertKind::Fired,
        at_ms: 30_000,
        value: 5,
        severity: Severity::Warn,
    };
    assert_eq!(e.poll(30_000), [fired]);
    sample(&mut e, 120_000, 0);
    sample(&mut e, 125_000, 5);
    sample(&mut e, 300_000, 0);
    assert!(e.poll(309_999).is_empty());
    assert_eq!(
        e.poll(310_000),
        [Alert {
            kind: AlertKind::Resolved,
            at_ms: 310_000,
            value: 0,
            ..fired
        }]
    );
    assert!(e.poll(u64::MAX).is_empty());
}

#[test]
fn short_pulse_never_fires() {
    let mut e = Evaluator::new(vec![rule(1)]);
    sample(&mut e, 0, 5);
    sample(&mut e, 20_000, 0);
    assert!(e.poll(u64::MAX).is_empty());
    let mut e = Evaluator::new(vec![rule(1)]);
    sample(&mut e, u64::MAX - 1, 5);
    assert!(e.poll(u64::MAX).is_empty());
}

#[test]
fn late_poll_and_save_are_equivalent() {
    let mut e = Evaluator::new(vec![Rule {
        cmp: Cmp::Le,
        ..rule(1)
    }]);
    let mut incremental = e.clone();
    let mut expected = vec![];
    for (t, x) in [
        (0, 1),
        (1, -1),
        (30_000, 5),
        (40_000, 0),
        (51_000, 2),
        (52_000, 1),
    ] {
        sample(&mut incremental, t, x);
        expected.extend(incremental.poll(t));
        sample(&mut e, t, x);
        e = Evaluator::decode(&e.encode()).unwrap();
    }
    expected.extend(incremental.poll(100_000));
    assert!(e.poll(29_999).is_empty());
    assert_eq!(
        expected
            .iter()
            .map(|a| (a.at_ms, a.value))
            .collect::<Vec<_>>(),
        [(30_000, -1), (40_000, 5), (82_000, 1)]
    );
    assert_eq!(e.poll(100_000), expected);
    assert_eq!(incremental, e);
}

#[test]
fn rollback_rejected_without_mutation() {
    let mut e = Evaluator::new(vec![rule(1)]);
    sample(&mut e, 10, 5);
    let original = e.clone();
    assert_eq!(e.feed(7, 9, 1, 9, 0), Err(FeedError::TimeWentBack));
    assert_eq!(e.feed(7, 9, 2, 10, 0), Err(FeedError::UnknownRule));
    assert_eq!(e, original);
    e.feed(7, 8, 1, 0, 5).unwrap();
    let bytes = e.encode();
    for n in 0..bytes.len() {
        assert!(Evaluator::decode(&bytes[..n]).is_err());
    }
    for i in 0..bytes.len() {
        let mut bad = bytes.clone();
        bad[i] ^= 1;
        assert!(Evaluator::decode(&bad).is_err());
    }
}

#[test]
fn simultaneous_events_sorted() {
    let mut e = Evaluator::new(vec![rule(2), rule(1)]);
    for (r, b, s) in [(2, 9, 1), (1, 6, 8), (1, 6, 2), (1, 4, 4)] {
        e.feed(b, s, r, 0, 1).unwrap();
    }
    e.feed(0, 0, 1, 1, 5).unwrap();
    let keys = e
        .poll(80_000)
        .into_iter()
        .map(|a| (a.at_ms, a.key.rule, a.key.base, a.key.subject))
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            (30_000, 1, 4, 4),
            (30_000, 1, 6, 2),
            (30_000, 1, 6, 8),
            (30_000, 2, 9, 1),
            (30_001, 1, 0, 0)
        ]
    );
}
