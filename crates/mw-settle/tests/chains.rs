mod toy;

use mw_settle::{fast_forward, NoteKind, NoteLog, Progress, Settleable};
use toy::Toy;

fn snapshot(t: &Toy, log: &NoteLog) -> (Vec<u8>, Vec<u8>) {
    (serde_json::to_vec(&t.state).unwrap(), log.encode())
}

fn by_ms(mut t: Toy, to: u64) -> (Vec<u8>, Vec<u8>) {
    for i in 1..=to {
        t.advance_to(i);
    }
    let mut notes = NoteLog::new();
    notes.extend(t.drain_notes());
    snapshot(&t, &notes)
}

fn drive(t: &mut Toy, log: &mut NoteLog, to: u64, budget: u32) -> Progress {
    let from = t.state.now;
    let p = fast_forward(t, from, to, budget).unwrap();
    assert_eq!(p.reached_ms, t.state.now);
    assert!(p.steps <= budget);
    log.extend(t.drain_notes());
    p
}

#[test]
fn chain_has_exact_zero_latency_start_and_finish_times() {
    let mut t = Toy::chain();
    let mut plates = Vec::new();
    let mut starts = Vec::new();
    let mut gears = Vec::new();
    while let Some(at) = t.next_event_ms(t.state.now) {
        let [a, b] = t.state.machines.as_slice() else {
            unreachable!()
        };
        if a.end == Some(at) {
            plates.push(at);
        }
        if b.end == Some(at) {
            gears.push(at);
        }
        t.advance_to(at);
        if t.state.machines[1].end == Some(at + 3000) {
            starts.push(at);
        }
    }
    assert_eq!(plates, (1..=10).map(|x| x * 2000).collect::<Vec<_>>());
    assert_eq!(starts, [4000, 8000, 12000, 16000, 20000]);
    assert_eq!(gears, [7000, 11000, 15000, 19000, 23000]);
    let mut t = Toy::chain();
    let mut log = NoteLog::new();
    assert!(drive(&mut t, &mut log, 600_000, 100).done);
    assert_eq!(t.state.slots[2].0, 5);
    assert!(t
        .state
        .machines
        .iter()
        .all(|m| m.blocked == Some(NoteKind::Starved)));
    assert_eq!(snapshot(&t, &log), by_ms(Toy::chain(), 600_000));
}

#[test]
fn split_and_resume_across_budget_and_mid_batch() {
    let expected = by_ms(Toy::chain(), 23_000);
    for (stop, budget) in [(23_000, 100), (5000, 100), (23_000, 3), (5000, 3)] {
        let mut t = Toy::chain();
        let mut log = NoteLog::new();
        drive(&mut t, &mut log, stop, budget);
        while !drive(&mut t, &mut log, 23_000, budget).done {}
        assert_eq!(snapshot(&t, &log), expected);
    }
}

#[test]
fn third_event_preserves_exact_work_in_progress() {
    let mut t = Toy::chain();
    let mut log = NoteLog::new();
    let start = t.state.clone();
    assert_eq!(
        drive(&mut t, &mut log, 23_000, 0),
        Progress {
            done: false,
            steps: 0,
            reached_ms: 0
        }
    );
    assert_eq!(t.state, start);
    assert_eq!(
        drive(&mut t, &mut log, 23_000, 3),
        Progress {
            done: false,
            steps: 3,
            reached_ms: 6000
        }
    );
    assert_eq!(t.state.slots, [(6, 10), (1, 10), (0, 10)]);
    assert_eq!(t.state.machines[0].end, Some(8000));
    assert_eq!(t.state.machines[1].end, Some(7000));
    assert!(drive(&mut t, &mut log, 23_000, 100).done);
    assert_eq!(snapshot(&t, &log), by_ms(Toy::chain(), 23_000));
}

#[test]
fn output_capacity_stops_at_twentieth_cycle() {
    for accelerated in [true, false] {
        let mut t = Toy::independent(100, 20, accelerated);
        let mut log = NoteLog::new();
        assert!(drive(&mut t, &mut log, 600_000, 100).done);
        assert_eq!(t.state.slots, [(60, 100), (20, 20)]);
        assert_eq!(t.state.energy_milli, 2_400_000);
        let report = log.report();
        let [n] = report.notes.as_slice() else {
            panic!()
        };
        assert_eq!(
            (n.first_ms, n.kind, n.count),
            (80_000, NoteKind::StoreFull, 1)
        );
    }
}

#[test]
fn proven_span_matches_ten_thousand_cycles() {
    let mut fast = Toy::independent(20_000, 10_000, true);
    let mut slow = Toy::independent(20_000, 10_000, false);
    let mut a = NoteLog::new();
    let mut b = NoteLog::new();
    let p = drive(&mut fast, &mut a, 40_000_000, 100);
    assert!(p.done && p.steps < 10);
    assert_eq!(drive(&mut slow, &mut b, 40_000_000, 10_000).steps, 10_000);
    assert_eq!(snapshot(&fast, &a), snapshot(&slow, &b));
}

fn random(seed: &mut u64, limit: u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*seed >> 16) % limit
}

#[test]
fn two_hundred_random_bases_match_per_ms_and_budgeted_replay() {
    let mut seed = 19731;
    for case in 0..200 {
        let mut base = Toy::default();
        for i in 0..(2 + random(&mut seed, 5)) {
            let stock = (i == 0 || random(&mut seed, 3) == 0).then(|| random(&mut seed, 101));
            let period = match (case, i) {
                (0, 0) => 1,
                (1, 0) => 10_000,
                _ => 1 + random(&mut seed, 10_000),
            };
            base.link(
                stock,
                1 + random(&mut seed, 3),
                period,
                random(&mut seed, 21),
            );
        }
        base.start();
        let to = 10_000 + random(&mut seed, 20_000);
        let reference = by_ms(base.clone(), to);
        let mut full = base.clone();
        let mut a = NoteLog::new();
        assert!(drive(&mut full, &mut a, to, u32::MAX).done);
        assert_eq!(snapshot(&full, &a), reference, "case {case}");
        let mut b = NoteLog::new();
        while !drive(&mut base, &mut b, to, 1 + random(&mut seed, 5) as u32).done {
            b = NoteLog::decode(&b.encode()).unwrap();
        }
        assert_eq!(snapshot(&base, &b), reference, "case {case}");
    }
}
