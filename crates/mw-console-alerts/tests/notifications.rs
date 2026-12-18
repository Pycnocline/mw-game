use mw_console_alerts::*;

const H: u64 = 3_600_000;
fn alert(at_ms: u64) -> Alert {
    Alert {
        key: Key {
            rule: 1,
            base: 7,
            subject: 5,
        },
        kind: AlertKind::Fired,
        at_ms,
        value: 9,
        severity: Severity::Warn,
    }
}
fn note(at_ms: u64) -> Notification {
    Notification {
        key: alert(at_ms).key,
        at_ms,
        count: 1,
        summary: false,
        resolved: false,
        severity: Severity::Warn,
    }
}
fn quiet() -> QuietHours {
    QuietHours {
        start_min: 1380,
        end_min: 420,
        utc_offset_min: 480,
        bypass: Severity::Critical,
    }
}

#[test]
fn repeated_only_in_summary() {
    let mut n = Notifier::new(600_000);
    assert_eq!(n.push(alert(0)), Some(note(0)));
    assert_eq!(n.push(alert(200_000)), None);
    assert_eq!(n.push(alert(400_000)), None);
    assert!(n.flush(599_999).is_empty());
    let mut n = Notifier::decode(&n.encode()).unwrap();
    assert_eq!(
        n.flush(600_000),
        [Notification {
            summary: true,
            count: 2,
            ..note(600_000)
        }]
    );
    assert_eq!(n.push(alert(700_000)), Some(note(700_000)));
    assert!(n.flush(1_300_000).is_empty());
}
#[test]
fn resolution_does_not_close_window() {
    let mut n = Notifier::new(600_000);
    n.push(alert(0));
    assert_eq!(
        n.push(Alert {
            kind: AlertKind::Resolved,
            ..alert(30)
        }),
        Some(Notification {
            resolved: true,
            ..note(30)
        })
    );
    assert_eq!(n.push(alert(90)), None);
    assert_eq!(n.push(alert(600_000)), Some(note(600_000)));
    assert_eq!(
        n.flush(700_000),
        [Notification {
            summary: true,
            ..note(600_000)
        }]
    );
}
#[test]
fn local_minute_boundaries() {
    let q = quiet();
    assert!(!q.is_quiet(15 * H - 1));
    assert!(q.is_quiet(15 * H));
    assert!(q.is_quiet(23 * H - 1));
    assert!(!q.is_quiet(23 * H));
    assert_eq!(q.next_end_ms(16 * H), 23 * H);
    assert_eq!(q.next_end_ms(16 * H + 999), 23 * H);
    let q = QuietHours {
        start_min: 60,
        end_min: 180,
        utc_offset_min: -120,
        ..q
    };
    assert!(!q.is_quiet(0));
    assert!(q.is_quiet(3 * H));
    assert!(!q.is_quiet(5 * H));
    assert_eq!(q.next_end_ms(3 * H + 7), 5 * H);
    assert_eq!(QuietHours::decode(&q.encode()), Ok(q));
}
#[test]
fn digest_bypass_and_capacity() {
    let mut g = Gate::new(quiet());
    let urgent = Notification {
        severity: Severity::Critical,
        ..note(17 * H + H / 2)
    };
    for t in [16 * H, 17 * H + H / 2, 20 * H, 22 * H + H / 2] {
        assert_eq!(g.push(note(t)), None);
    }
    assert_eq!(g.push(urgent), Some(urgent));
    assert_eq!(g.push(note(23 * H)), Some(note(23 * H)));
    assert_eq!(g.on_time(23 * H - 1), None);
    let mut g = Gate::decode(&g.encode()).unwrap();
    for i in (0..28).rev() {
        assert_eq!(g.push(note(40 * H + i)), None);
    }
    let d = g.on_time(23 * H).unwrap();
    assert_eq!(d.items.len(), 4);
    assert!(d.items.iter().all(|n| n.severity == Severity::Warn));
    assert_eq!(g.on_time(23 * H), None);
    let d = g.on_time(47 * H).unwrap();
    assert_eq!(
        d.items,
        (0..20).map(|i| note(40 * H + i)).collect::<Vec<_>>()
    );
    assert_eq!(d.dropped, 8);
    assert_eq!(Digest::decode(&d.encode()), Ok(d));
    assert_eq!(g.on_time(47 * H), None);
}
#[test]
fn minimal_utf8_payload() {
    let p = |n, r| build_payload("北矿场", 7, "停电", n, r);
    assert_eq!(
        p(1, false),
        PushPayload {
            title: "北矿场".into(),
            body: "停电".into(),
            url: "/base/7".into()
        }
    );
    assert_eq!(p(3, false).body, "停电 ×3");
    assert_eq!(p(3, true).body, "停电 已恢复");
    assert_eq!(
        build_payload("", 1, &"字".repeat(200), 3, false).body,
        "字".repeat(53)
    );
}
