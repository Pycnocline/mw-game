pub(super) struct Stats {
    pub steps: usize,
    pub total_ns: u64,
    pub p99_step_ns: u64,
    pub peak_backlog_ns: u64,
    pub end_backlog_ns: u64,
}

pub(super) fn summarize(mut times: Vec<u64>, tps: u64, duration_ms: u64) -> Stats {
    let (mut previous, mut backlog, mut peak) = (0, 0_u64, 0);
    for (i, elapsed) in times.iter().enumerate() {
        // Compute rational deadlines from the origin. No credit for earlier
        // idle time. A final short step only gets its remaining time budget.
        let deadline = ((i as u64 + 1) * 1_000_000_000 / tps).min(duration_ms * 1_000_000);
        backlog = (backlog + elapsed).saturating_sub(deadline - previous);
        peak = peak.max(backlog);
        previous = deadline;
    }
    times.sort_unstable();
    Stats {
        steps: times.len(),
        total_ns: times.iter().sum(),
        p99_step_ns: times[(times.len() * 99).div_ceil(100) - 1],
        peak_backlog_ns: peak,
        end_backlog_ns: backlog,
    }
}

// One process-wide high-water mark, including validation. Never attribute
// this cumulative measurement to an individual row or infer it from RSS.
pub(super) fn peak_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let value = status.lines().find_map(|s| s.strip_prefix("VmHWM:"))?;
    value.split_whitespace().next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backlog_carries_over_then_recovers_and_p99_uses_nearest_rank() {
        let mut times = vec![1_000_000; 100];
        times[10] = 70_000_000;
        times[11] = 60_000_000;
        let stats = summarize(times, 20, 5_000);
        assert_eq!(stats.p99_step_ns, 60_000_000);
        assert_eq!(
            (stats.peak_backlog_ns, stats.end_backlog_ns),
            (30_000_000, 0)
        );
        let tail = summarize(vec![10_000_000, 5_000_000], 60, 20);
        assert_eq!(tail.end_backlog_ns, 1_666_666);
    }
}
