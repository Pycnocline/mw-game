use crate::{BenchError, CaseResult};
use std::collections::BTreeMap;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stats {
    pub n: usize,
    pub min_ns: u64,
    pub median_ns: u64,
    pub p99_ns: u64,
    pub total_ns: u64,
    pub mean_ns: u64,
    pub peak_backlog_ns: u64,
    pub end_backlog_ns: u64,
}
/// Reject empty samples, unrepresentable totals and a zero target rate.
pub fn stats(samples: &[u64], tps: Option<u64>, duration_ms: u64) -> Result<Stats, BenchError> {
    if samples.is_empty() {
        return Err(BenchError::EmptySamples);
    }
    if tps == Some(0) {
        return Err(BenchError::InvalidRate);
    }
    let (mut previous, mut peak, mut backlog, mut total) = (0u128, 0u128, 0u128, 0u64);
    for (i, &elapsed) in samples.iter().enumerate() {
        total = total.checked_add(elapsed).ok_or(BenchError::Overflow)?;
        if let Some(tps) = tps {
            let deadline = (((i as u128 + 1) * 1_000_000_000) / u128::from(tps))
                .min(u128::from(duration_ms) * 1_000_000);
            backlog = (backlog + u128::from(elapsed)).saturating_sub(deadline - previous);
            peak = peak.max(backlog);
            previous = deadline;
        }
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let q = |p: u128| sorted[(n as u128 * p).div_ceil(1000) as usize - 1];
    Ok(Stats {
        n,
        min_ns: sorted[0],
        median_ns: q(500),
        p99_ns: q(990),
        total_ns: total,
        mean_ns: total / n as u64,
        peak_backlog_ns: peak as u64,
        end_backlog_ns: backlog as u64,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regression {
    pub name: String,
    pub base_median_ns: u64,
    pub new_median_ns: u64,
}

pub fn regressions(
    base: &[CaseResult],
    new: &[CaseResult],
    threshold_permille: u64,
) -> Vec<Regression> {
    let prior: BTreeMap<_, _> = base.iter().map(|c| (&c.name, c.stats.median_ns)).collect();
    let mut out = Vec::new();
    for c in new {
        let Some(&old) = prior.get(&c.name) else {
            continue;
        };
        let now = c.stats.median_ns;
        // Subtract before scaling so even the largest threshold cannot overflow.
        if u128::from(now.saturating_sub(old)) * 1000
            > u128::from(old) * u128::from(threshold_permille)
        {
            out.push(Regression {
                name: c.name.clone(),
                base_median_ns: old,
                new_median_ns: now,
            })
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
