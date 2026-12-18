use mw_bench::*;
use std::collections::BTreeMap;
#[test]
fn integer_rank_and_permutation() {
    let s = stats(&[5, 3, 9, 1, 7], None, 0).unwrap();
    assert_eq!(
        (s.n, s.min_ns, s.median_ns, s.p99_ns, s.total_ns, s.mean_ns),
        (5, 1, 5, 9, 25, 5)
    );
    assert_eq!(stats(&[1, 2, 3, 4], None, 0).unwrap().median_ns, 2);
    assert_eq!(stats(&[], None, 0), Err(BenchError::EmptySamples));
    assert_eq!(stats(&[u64::MAX, 1], None, 0), Err(BenchError::Overflow));
    assert_eq!(stats(&[1], Some(0), 1), Err(BenchError::InvalidRate));
    for n in 1u64..=400 {
        let mut v: Vec<_> = (1..=n).collect();
        let a = stats(&v, None, 0).unwrap();
        v.reverse();
        v.rotate_left(n as usize / 3);
        assert_eq!(a, stats(&v, None, 0).unwrap());
        assert_eq!(
            (a.median_ns, a.p99_ns),
            (n.div_ceil(2), (99 * n).div_ceil(100))
        );
    }
}
#[test]
fn backlog_matches_deadlines() {
    let mut t = [1_000_000; 100];
    t[9] = 70_000_000;
    t[10] = 60_000_000;
    let s = stats(&t, Some(20), 5000).unwrap();
    assert_eq!(
        (s.p99_ns, s.peak_backlog_ns, s.end_backlog_ns),
        (60_000_000, 30_000_000, 0)
    );
    assert_eq!(
        stats(&[0, 60_000_000], Some(20), 75)
            .unwrap()
            .end_backlog_ns,
        35_000_000
    );
}
struct Fake(std::vec::IntoIter<u64>);
impl Clock for Fake {
    fn now_ns(&mut self) -> u64 {
        self.0.next().unwrap()
    }
}
struct Sample(&'static str, bool);
impl Case for Sample {
    fn name(&self) -> &str {
        self.0
    }
    fn params(&self) -> Vec<(String, i64)> {
        vec![("lines".into(), 2)]
    }
    fn setup(&self) -> Box<dyn Runner> {
        Box::new(Iteration(0, self.1))
    }
}
struct Iteration(u64, bool);
impl Runner for Iteration {
    fn run_once(&mut self) -> u64 {
        self.0 += u64::from(self.1);
        self.0
    }
}
fn fake() -> Fake {
    Fake(vec![0, 10, 10, 25, 25, 28, 28, 36, 36, 101, 101, 110].into_iter())
}
#[test]
fn deterministic_registry() {
    let mut r = Registry::new();
    let cfg = RunConfig {
        warmup: 0,
        iters: 2,
        target_tps: None,
        duration_ms: 0,
    };
    for n in ["group/b", "other/c", "group/a"] {
        r.register(Box::new(Sample(n, false))).unwrap()
    }
    for n in ["group/b", "Group/x", "group/a b", "g//z"] {
        assert!(r.register(Box::new(Sample(n, false))).is_err())
    }
    let v = r.run("group/", &cfg, &mut fake()).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].name, "group/a");
    assert_eq!(v[1].name, "group/b");
    assert_eq!(v[0].stats, stats(&[10, 15], None, 0).unwrap());
    assert_eq!(v[1].stats, stats(&[3, 8], None, 0).unwrap());
    r.register(Box::new(Sample("group/c", true))).unwrap();
    let report = r.run_report("group/", &cfg, &mut fake());
    assert_eq!(
        report.errors,
        [BenchError::Nondeterministic {
            name: "group/c".into(),
            iter: 1
        }]
    );
    assert_eq!(report.results, v);
    let mut bad = Fake(vec![2, 1].into_iter());
    assert_eq!(
        r.run("other", &cfg, &mut bad),
        Err(BenchError::ClockReversed)
    );
}
fn result(n: u64) -> CaseResult {
    CaseResult {
        name: "small/test".into(),
        digest: 0xbeef,
        stats: stats(&[n], None, 0).unwrap(),
        params: vec![("delay".into(), -1)],
    }
}
#[test]
fn regression_limits() {
    let base = [result(1000)];
    assert!(regressions(&base, &[result(1050)], 50).is_empty());
    assert_eq!(regressions(&base, &[result(1051)], 50).len(), 1);
    assert!(regressions(&base, &[], 0).is_empty());
    assert!(regressions(&[], &base, 0).is_empty());
    // At base=1000 the limit is MAX+1000. At 999 it is strictly below MAX.
    assert!(regressions(&base, &[result(u64::MAX)], u64::MAX).is_empty());
    assert_eq!(
        regressions(&[result(999)], &[result(u64::MAX)], u64::MAX).len(),
        1
    );
}
#[test]
fn portable_results() {
    let v = vec![result(19)];
    let meta = BTreeMap::from([("platform".into(), "test".into())]);
    let txt = to_json(&v, &meta);
    assert_eq!(txt, to_json(&v, &meta));
    assert!(txt.contains("\"digest\":\"000000000000beef\""));
    assert!(!txt.contains('.'));
    assert!(from_json(&txt.replace("beef", "BEEF")).is_err());
    assert_eq!(from_json(&txt), Ok((meta, v)));
}
