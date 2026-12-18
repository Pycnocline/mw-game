//! Independent M0 lines only. Correctness and timing use fresh worker pools.
mod metrics;
mod pool;
mod workers;

use crate::{Fixture, Replay};
use serde_json::{json, Value};

const RATES: [u64; 3] = [20, 60, 120];
const WORKERS: [usize; 4] = [1, 2, 4, 8];

struct Workload<'a> {
    fixture: &'a Fixture,
    starts: Vec<Replay>,
    lines: usize,
    duration_ms: u64,
    probes: Vec<u64>,
}

impl<'a> Workload<'a> {
    fn new(fixture: &'a Fixture, options: &[String]) -> Result<Self, String> {
        let (mut lines, mut duration) = (None, None);
        for pair in options.chunks(2) {
            let [flag, number] = pair else {
                return Err(crate::HELP.into());
            };
            match flag.as_str() {
                "--lines" if lines.is_none() => {
                    lines = Some(number.parse::<usize>().map_err(|_| crate::HELP)?)
                }
                "--duration-ms" if duration.is_none() => {
                    duration = Some(number.parse::<u64>().map_err(|_| crate::HELP)?)
                }
                _ => return Err(crate::HELP.into()),
            }
        }
        let count = fixture.cases.len();
        let lines = lines.unwrap_or(count.max(256));
        let min = count.max(8);
        if !(min..=100_000).contains(&lines) {
            return Err(format!(
                "--lines must be in {min}..=100000 to cover every case and worker"
            ));
        }
        let mut starts = Vec::with_capacity(count);
        let mut end = 0;
        let mut probes = Vec::new();
        for case in &fixture.cases {
            let start = fixture.start(case)?;
            // Preflight all original assertions even if a short benchmark is requested.
            let finish = crate::replay(&start, case).map_err(|e| format!("{}: {e}", case.name))?;
            end = end.max(finish);
            starts.push(start);
            probes.extend(case.expected.checkpoints.iter().map(|p| p.at_ms));
        }
        let duration_ms = duration.unwrap_or(end);
        // Bound the P99 sample buffer and all tick/deadline arithmetic.
        if !(1..=86_400_000).contains(&duration_ms) {
            return Err("--duration-ms must be in 1..=86400000".into());
        }
        probes.sort_unstable();
        probes.dedup();
        Ok(Self {
            fixture,
            starts,
            lines,
            duration_ms,
            probes,
        })
    }

    fn check(
        &self,
        lines: &[Replay],
        offset: usize,
        reference: &[Replay],
        at: u64,
    ) -> Result<(), String> {
        for (slot, actual) in lines.iter().enumerate() {
            let index = offset + slot;
            let case = index % reference.len();
            if actual != &reference[case] {
                return Err(format!(
                    "line={index} case={} at_ms={at} internal state differs from events: expected {:?}, actual {actual:?}",
                    self.fixture.cases[case].name, reference[case]
                ));
            }
        }
        Ok(())
    }
}

pub(super) fn run(fixture: &Fixture, options: &[String]) -> Result<Value, String> {
    let workload = Workload::new(fixture, options)?;
    for tps in RATES {
        for threads in WORKERS {
            workers::execute(&workload, tps, threads, true)?;
        }
    }

    let mut rows = Vec::new();
    for tps in RATES {
        let mut single_ns = None;
        for threads in WORKERS {
            let times = workers::execute(&workload, tps, threads, false)?;
            let stats = metrics::summarize(times, tps, workload.duration_ms);
            let base = *single_ns.get_or_insert(stats.total_ns);
            rows.push(json!({
                "workers": threads,
                "tps": tps,
                "steps": stats.steps,
                "total_ns": stats.total_ns,
                "p99_step_ns": stats.p99_step_ns,
                "peak_backlog_ns": stats.peak_backlog_ns,
                "end_backlog_ns": stats.end_backlog_ns,
                "speedup_vs_1": (stats.total_ns != 0).then(|| base as f64 / stats.total_ns as f64),
            }));
        }
    }
    let cases: Vec<_> = fixture.cases.iter().map(|c| &c.name).collect();
    let checkpoints: usize = fixture
        .cases
        .iter()
        .map(|c| c.expected.checkpoints.len())
        .sum();
    Ok(json!({
        "format": "mw-game/independent-lines/v1",
        "coordination": "lockstep_caller_participates",
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "available_parallelism": std::thread::available_parallelism().ok().map(|n| n.get()),
        "debug_assertions": cfg!(debug_assertions),
        "lines": workload.lines,
        "duration_ms": workload.duration_ms,
        "round_robin_cases": cases,
        "preflight_checkpoints": checkpoints,
        "validated": "events_at_every_step_and_checkpoint",
        "process_peak_rss_kib": metrics::peak_rss_kib(),
        "rows": rows,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_rejects_a_bad_checkpoint_after_the_timing_window() {
        let mut fixture = Fixture::parse(crate::EXAMPLE).unwrap();
        let point = &mut fixture.cases[0].expected.checkpoints[1];
        point.fields.insert("eta_ms".into(), json!(1));
        let err = run(&fixture, &["--duration-ms".into(), "1".into()]).unwrap_err();
        assert!(
            err.contains("continuous") && err.contains("at_ms=10000") && err.contains("eta_ms")
        );
    }

    #[test]
    fn equal_snapshots_do_not_mask_a_different_pending_command() {
        let fixture = Fixture::parse(crate::EXAMPLE).unwrap();
        let workload = Workload::new(&fixture, &[]).unwrap();
        let reference = &workload.starts;
        assert_eq!(reference[0].snapshot(), reference[1].snapshot());
        let err = workload
            .check(&reference[1..2], 0, reference, 0)
            .unwrap_err();
        assert!(err.contains("line=0 case=continuous at_ms=0"));
    }
}
