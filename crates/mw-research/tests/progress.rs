mod common;

use common::hash;
const SAMPLE: &str = include_str!("../data/research.txt");
use mw_research::{BenchInput, DoneSet, Lab, Pause, QueueError, ResearchGraph as Graph};

const PRESS: &str = "research.press_t3";
const LINE: &str = "research.line_t3";

fn sample(bench: u32, sample_present: bool) -> BenchInput {
    BenchInput {
        bench,
        sample_present,
    }
}

fn lab() -> Lab {
    let mut lab = Lab::new(Graph::parse(SAMPLE).unwrap());
    lab.enqueue(1, PRESS).unwrap();
    lab
}

#[test]
fn one_or_two_rooms_fractional_finish_and_saved_unlock() {
    let g = Graph::parse(SAMPLE).unwrap();
    let mut one = lab();
    let benches = [sample(1, true)];
    assert_eq!(one.eta_ms(1, 100), Some(60_000));
    assert_eq!(one.enqueue(2, LINE), Err(QueueError::NotAvailable));
    assert_eq!(one.enqueue(2, PRESS), Err(QueueError::Duplicate));
    assert_eq!(one.enqueue(2, "absent"), Err(QueueError::Unknown));
    assert!(one.advance(59_999, 100, &benches).finished.is_empty());
    assert_eq!(one.progress(1), Some(5999));
    assert_eq!(one.job(1).unwrap().progress_milli, 5_999_900);
    assert_eq!(one.eta_ms(1, 100), Some(1));
    assert_eq!(one.advance(1, 100, &benches).finished, [PRESS]);
    assert!(one.advance(1, 100, &benches).finished.is_empty());
    let mut restored = Lab::decode(g.clone(), &one.encode()).unwrap();
    assert!(g.recipe_unlocked("recipe.press_plate", restored.done()));
    assert_eq!(restored.enqueue(2, PRESS), Err(QueueError::AlreadyDone));
    restored.enqueue(2, LINE).unwrap();
    let mut two = lab();
    assert_eq!(two.eta_ms(1, 200), Some(30_000));
    assert_eq!(two.advance(30_000, 200, &benches).finished, [PRESS]);
    assert_eq!(one, two);
}

#[test]
fn pauses_hold_progress_and_lose_unused_compute() {
    for (at, rate, present, reason) in [
        (20_000, 0, true, Pause::NoCompute),
        (40_000, 100, false, Pause::NoSample),
    ] {
        let mut l = lab();
        l.advance(at, 100, &[sample(1, true)]);
        assert_eq!(l.progress(1), Some(at / 10));
        let s = l.advance_timed(10_000, rate, &[sample(1, present)]);
        assert_eq!(s.step.pauses, [(1, reason)]);
        assert_eq!(s.discarded_milli, u128::from(rate) * 10_000);
        assert_eq!(l.progress(1), Some(at / 10));
        assert_eq!(l.eta_ms(1, rate), None);
        let s = l.advance_timed(60_000, 100, &[sample(1, true)]);
        assert_eq!(s.step.finished, [PRESS]);
        assert_eq!(at + 10_000 + s.offsets_ms[0], 70_000);
    }
}

#[test]
fn skip_unready_bench_and_carry_surplus_within_ms() {
    let g = Graph::parse("a|A|1|x|-|-|1\nb|B|2|x|-|-|1\nc|C|1|-|-|-|1").unwrap();
    let mut l = Lab::new(g);
    l.enqueue(2, "a").unwrap();
    assert_eq!(l.enqueue(2, "b"), Err(QueueError::Duplicate));
    l.enqueue(1, "b").unwrap();
    l.enqueue(3, "c").unwrap();
    assert_eq!(l.eta_ms(1, 1500), Some(2));
    let s = l.advance(1, 1500, &[sample(1, true)]);
    assert_eq!(s.pauses, [(2, Pause::NoSample), (3, Pause::NoCompute)]);
    assert_eq!(l.job(1).unwrap().progress_milli, 1500);
    assert_eq!(l.eta_ms(3, 1500), Some(1));
    assert_eq!(l.advance(1, 1500, &[sample(1, true)]).finished, ["b", "c"]);
    assert_eq!(l.advance(1, 0, &[]).pauses, [(2, Pause::NoSample)]);
    l.cancel(2);
    assert_eq!(l.progress(2), None);
    l.enqueue(1, "a").unwrap();
    let s = l.advance_timed(u64::MAX, u64::MAX, &[sample(1, true)]);
    assert_eq!(s.offsets_ms, [1]);
    assert_eq!(s.discarded_milli, u128::from(u64::MAX).pow(2) - 1000);
}

#[test]
fn corrupted_or_stale_saves_rejected() {
    let g = Graph::parse(SAMPLE).unwrap();
    let mut l = lab();
    l.scope = 7;
    l.advance(60_000, 100, &[sample(1, true)]);
    l.enqueue(1, LINE).unwrap();
    let b = l.encode();
    assert_eq!(Lab::decode(g.clone(), &b).unwrap(), l);
    for n in 0..b.len() {
        assert!(Lab::decode(g.clone(), &b[..n]).is_err());
    }
    for index in [0, b.len() - 1, b.len() - 2] {
        let mut invalid = b.clone();
        invalid[index] = 255;
        assert!(Lab::decode(g.clone(), &invalid).is_err());
    }
    for id in [PRESS, LINE] {
        let changed = Graph::parse(&SAMPLE.replace(id, "changed")).unwrap();
        assert!(Lab::decode(changed, &b).is_err());
    }
    let mut done = l.done().encode();
    assert_eq!(&DoneSet::decode(&done).unwrap(), l.done());
    done.push(0);
    assert!(DoneSet::decode(&done).is_err());
}

fn run(seed: u64, split: u64) -> (Vec<u8>, Vec<(String, u64)>, u128) {
    let g = Graph::parse("a|A|120|x|-|-|1\nb|B|650|x|-|-|1\nc|C|1000|-|-|-|1").unwrap();
    let mut l = Lab::new(g.clone());
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        l.enqueue(i as u32, id).unwrap();
    }
    let mut elapsed = 0;
    let mut events = Vec::new();
    let mut discard = 0;
    let mut input = 0;
    for i in 0..4 {
        let key = seed * 100 + i * 5;
        let rate = hash(key) % 5000;
        let mut dt = 50 + hash(key + 1) % 300;
        let benches = [
            sample(0, hash(key + 2) > 2000),
            sample(1, hash(key + 3) > 2000),
        ];
        input += u128::from(rate * dt);
        while dt > 0 {
            let chunk = match split {
                0 => dt,
                1 => 1,
                _ => dt.min(1 + hash(seed + elapsed) % 50),
            };
            let s = l.advance_timed(chunk, rate, &benches);
            events.extend(
                s.step
                    .finished
                    .into_iter()
                    .zip(s.offsets_ms)
                    .map(|(id, t)| (id, t + elapsed)),
            );
            discard += s.discarded_milli;
            elapsed += chunk;
            dt -= chunk;
            if split == 2 {
                l = Lab::decode(g.clone(), &l.encode()).unwrap();
            }
        }
        let done: u128 = l
            .done()
            .iter()
            .map(|id| u128::from(g.get(id).unwrap().cost) * 1000)
            .sum();
        let jobs: u128 = (0..3)
            .filter_map(|i| l.job(i))
            .map(|j| u128::from(j.progress_milli))
            .sum();
        assert_eq!(input, done + jobs + discard);
    }
    (l.encode(), events, discard)
}

#[test]
fn five_hundred_schedules_conserve_compute_and_finish_at_same_ms() {
    for seed in 0..500 {
        let full = run(seed, 0);
        assert_eq!(run(seed, 1), full);
        assert_eq!(run(seed, 2), full);
    }
}
