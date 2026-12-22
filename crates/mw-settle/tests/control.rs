use mw_settle::*;

fn note(i: u32) -> Note {
    Note {
        base: 1,
        kind: NoteKind::StoreFull,
        subject: i,
        amount: 1,
        at_ms: u64::from(i),
    }
}

#[test]
fn dormancy_starts_only_beyond_seven_days() {
    let p = Policy::default();
    assert_eq!(p.settle_target(0, 864_000_000), (604_800_000, true));
    assert_eq!(p.settle_target(0, 604_800_000), (604_800_000, false));
    assert_eq!(p.settle_target(100, 1000), (1000, false));
    assert_eq!(
        p.settle_target(500_000_000, 864_000_000),
        (864_000_000, false)
    );
    assert_eq!(p.settle_target(u64::MAX - 1, u64::MAX), (u64::MAX, false));
    assert_eq!(Policy::decode(&p.encode()).unwrap(), p);
}

#[test]
fn merge_adjacent_then_keep_first_and_last_32() {
    let mut log = NoteLog::new();
    for at_ms in [10, 20, 30, 40, 50] {
        log.push(Note { at_ms, ..note(1) });
    }
    let report = log.report();
    let [n] = report.notes.as_slice() else {
        panic!()
    };
    assert_eq!((n.count, n.first_ms, n.last_ms, n.amount), (5, 10, 50, 5));
    log.extend([
        Note { base: 2, ..note(1) },
        Note {
            kind: NoteKind::Starved,
            ..note(1)
        },
        note(1),
    ]);
    assert_eq!(log.report().notes.len(), 4);

    let mut log = NoteLog::new();
    for i in 0..100 {
        log.push(note(i));
        log.push(note(i));
        log = NoteLog::decode(&log.encode()).unwrap();
    }
    let r = log.report();
    assert_eq!(r.dropped, 36);
    assert!(r.notes.iter().all(|n| n.count == 2));
    assert!(r.notes.iter().map(|n| n.subject).eq((0..32).chain(68..100)));
    log.push(Note {
        amount: u64::MAX,
        ..note(99)
    });
    assert_eq!(log.report().notes[63].amount, u64::MAX);
    assert_eq!(log.report().dropped, 36);
}

#[test]
fn schedule_ties_replace_cancel_and_pop_once() {
    let mut s = Scheduler::new();
    s.schedule(2, 500);
    s.schedule(1, 500);
    s.schedule(3, 100);
    assert_eq!(s.pop_due(400), [(3, 100)]);
    assert_eq!(s.pop_due(500), [(1, 500), (2, 500)]);
    s.schedule(2, 600);
    s.schedule(2, 900);
    s.schedule(1, 700);
    s.cancel(1);
    s.cancel(1);
    s = Scheduler::decode(&s.encode()).unwrap();
    assert!(s.pop_due(800).is_empty());
    assert_eq!(s.pop_due(900), [(2, 900)]);
    assert!(s.pop_due(u64::MAX).is_empty());
}

struct Clock {
    next: Option<u64>,
    run: Option<SteadyRun>,
    at: u64,
}

impl Settleable for Clock {
    fn next_event_ms(&self, _: u64) -> Option<u64> {
        self.next
    }
    fn advance_to(&mut self, to: u64) {
        self.at = to;
    }
    fn drain_notes(&mut self) -> Vec<Note> {
        Vec::new()
    }
    fn steady_run(&self, _: u64) -> Option<SteadyRun> {
        self.run
    }
    fn skip_steady(&mut self, run: SteadyRun, n: u64) {
        self.at += run.period_ms * n;
    }
}

#[test]
fn stuck_events_fail_before_any_steady_skip() {
    for event in [9, 10] {
        let mut c = Clock {
            next: Some(event),
            run: Some(SteadyRun {
                period_ms: 2,
                max_cycles: 8,
            }),
            at: 10,
        };
        assert_eq!(
            fast_forward(&mut c, 10, 100, 5),
            Err(SettleError::Stuck { at_ms: 10 })
        );
        assert_eq!(c.at, 10);
    }
}

#[test]
fn degenerate_runs_idle_and_clock_limit() {
    for (period_ms, max_cycles) in [(0, 3), (1, 0), (2, u64::MAX)] {
        let mut c = Clock {
            next: None,
            run: Some(SteadyRun {
                period_ms,
                max_cycles,
            }),
            at: 1,
        };
        let p = fast_forward(&mut c, 1, u64::MAX, 1).unwrap();
        assert_eq!(
            p,
            Progress {
                reached_ms: u64::MAX,
                done: true,
                steps: 1
            }
        );
        assert_eq!(c.at, p.reached_ms);
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        assert_eq!(fast_forward(&mut c, u64::MAX, 5, 1).unwrap().steps, 0);
        assert_eq!(c.at, u64::MAX);
    }
}

#[test]
fn reject_bad_version_truncation_invalid_groups_and_duplicate_timers() {
    let mut log = NoteLog::new();
    log.push(note(1));
    let bytes = log.encode();
    for i in 0..bytes.len() {
        assert!(NoteLog::decode(&bytes[..i]).is_err());
    }
    let mut invalid = bytes.clone();
    invalid[0] = 0;
    assert_eq!(NoteLog::decode(&invalid), Err(DecodeError::Version));
    assert!(Policy::decode(&bytes).is_err());
    let mut r = log.report();
    r.notes[0].count = 0;
    assert!(NoteLog::decode(&r.encode()).is_err());
    assert!(Scheduler::decode(b"\x01S[[100,1],[200,1]]").is_err());
    assert!(Scheduler::decode(b"\x01S[[100,1],[99,2]]").is_err());
}

/// 最早时刻随时等于逐个找最小值的结果。
#[test]
fn next_due_matches_scanning_every_booking() {
    let (mut s, mut all) = (Scheduler::new(), std::collections::BTreeMap::new());
    assert_eq!(s.next_due(), None);
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    let mut now = 0;
    for _ in 0..5000 {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let (base, at) = ((rng >> 20) as u32 % 40, now + 1 + (rng >> 32) % 90);
        match (rng >> 8) & 7 {
            0 => {
                s.cancel(base);
                all.remove(&base);
            }
            1 => {
                now += at % 7;
                let due = s.pop_due(now);
                assert!(due.iter().all(|(b, t)| all.remove(b) == Some(*t)));
            }
            _ => {
                s.schedule(base, at);
                all.insert(base, at);
            }
        }
        assert_eq!(s.next_due(), all.values().copied().min());
    }
}
