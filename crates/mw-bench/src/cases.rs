use crate::{stats, Stats};
use std::{collections::BTreeMap, time::Instant};
pub trait Clock {
    fn now_ns(&mut self) -> u64;
}
pub struct SystemClock {
    origin: Instant,
}
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}
impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl Clock for SystemClock {
    fn now_ns(&mut self) -> u64 {
        u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}
pub trait Runner {
    fn run_once(&mut self) -> u64;
}
pub trait Case {
    fn name(&self) -> &str;
    fn params(&self) -> Vec<(String, i64)>;
    fn setup(&self) -> Box<dyn Runner>;
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BenchError {
    Duplicate(String),
    InvalidName(String),
    EmptySamples,
    InvalidRate,
    Overflow,
    ClockReversed,
    Nondeterministic { name: String, iter: u32 },
    BadJson,
}
#[derive(Debug, Clone)]
pub struct RunConfig {
    pub warmup: u32,
    pub iters: u32,
    pub target_tps: Option<u64>,
    pub duration_ms: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    pub name: String,
    pub params: Vec<(String, i64)>,
    pub digest: u64,
    pub stats: Stats,
}
#[derive(Default)]
pub struct Registry {
    cases: BTreeMap<String, Box<dyn Case>>,
}
#[derive(Default, Debug)]
pub struct RunReport {
    pub results: Vec<CaseResult>,
    pub errors: Vec<BenchError>,
}
pub(crate) fn valid_name(name: &str) -> bool {
    name.contains('/')
        && !name.split('/').any(str::is_empty)
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_/-".contains(&b))
}
impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, c: Box<dyn Case>) -> Result<(), BenchError> {
        let name = c.name().to_owned();
        if !valid_name(&name) {
            return Err(BenchError::InvalidName(name));
        }
        if self.cases.contains_key(&name) {
            return Err(BenchError::Duplicate(name));
        }
        self.cases.insert(name, c);
        Ok(())
    }
    pub fn run(
        &self,
        filter: &str,
        cfg: &RunConfig,
        clock: &mut dyn Clock,
    ) -> Result<Vec<CaseResult>, BenchError> {
        let report = self.run_report(filter, cfg, clock);
        if let Some(e) = report.errors.into_iter().next() {
            Err(e)
        } else {
            Ok(report.results)
        }
    }
    /// Keep successful measurements even when another case changes its digest.
    pub fn run_report(&self, filter: &str, cfg: &RunConfig, clock: &mut dyn Clock) -> RunReport {
        let mut report = RunReport::default();
        if cfg.iters == 0 {
            report.errors.push(BenchError::EmptySamples);
            return report;
        }
        if cfg.target_tps == Some(0) {
            report.errors.push(BenchError::InvalidRate);
            return report;
        }
        for (name, c) in &self.cases {
            if !name.contains(filter) {
                continue;
            }
            match measure(name, c.as_ref(), cfg, clock) {
                Ok(r) => report.results.push(r),
                Err(e) => report.errors.push(e),
            }
        }
        report
    }
}
fn measure(
    name: &str,
    case: &dyn Case,
    cfg: &RunConfig,
    clock: &mut dyn Clock,
) -> Result<CaseResult, BenchError> {
    let mut runner = case.setup();
    let mut digest = None;
    let mut samples = Vec::new();
    for iter in 0..u64::from(cfg.warmup) + u64::from(cfg.iters) {
        let timed = iter >= u64::from(cfg.warmup);
        let start = timed.then(|| clock.now_ns());
        let value = runner.run_once();
        if let Some(start) = start {
            samples.push(
                clock
                    .now_ns()
                    .checked_sub(start)
                    .ok_or(BenchError::ClockReversed)?,
            );
        }
        if *digest.get_or_insert(value) != value {
            return Err(BenchError::Nondeterministic {
                name: name.into(),
                iter: iter.try_into().unwrap_or(u32::MAX),
            });
        }
    }
    Ok(CaseResult {
        name: name.into(),
        params: case.params(),
        digest: digest.ok_or(BenchError::EmptySamples)?,
        stats: stats(&samples, cfg.target_tps, cfg.duration_ms)?,
    })
}
