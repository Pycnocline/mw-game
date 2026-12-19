//! 基准运行器单元测试：百分位公式、失败单列、参数解析与短程不变量。

use super::*;
use crate::bench::stats::HostInfo;
use std::time::Duration;

#[test]
fn percentile_uses_ascending_rank_and_keeps_slow_samples() {
    let mut one = vec![42];
    assert_eq!(percentile_us(&mut one, 50), Some(42));
    assert_eq!(percentile_us(&mut one, 95), Some(42));
    assert_eq!(percentile_us(&mut one, 99), Some(42));

    let mut empty: Vec<u64> = Vec::new();
    assert_eq!(percentile_us(&mut empty, 95), None);

    // 20 个样本含 1 个极端慢样本：升序第 ceil(20*95/100)=19 个，第 20 个在 max 和 p99 中保留。
    let mut twenty: Vec<u64> = (1..=19).map(|x| x * 100).collect();
    twenty.push(99_999);
    let s = summarize_us(&twenty);
    assert_eq!(s.count, 20);
    assert_eq!(s.min_us, 100);
    assert_eq!(s.p50_us, 1000);
    assert_eq!(s.p95_us, 1900);
    assert_eq!(s.p99_us, 99_999);
    assert_eq!(s.max_us, 99_999);
    assert!(s.mean_us > 5000.0);
}

#[test]
fn failures_are_reported_separately_without_dropping_samples() {
    let sample = EnterSample {
        playable_collision_us: 1000,
        playable_us: 2000,
        view_ready_us: 5000,
        target_chunks: 10,
        loaded_chunks: 10,
        meshed_chunks: 10,
        queue_peaks: mw_stream::QueuePeaks::default(),
        peak_rss_kib: Some(4096),
        cache_method: "empty_dir".to_string(),
        edit_persisted: None,
    };
    let rep = ScenarioReport::from_samples(
        "new",
        4,
        2,
        &[sample],
        vec![RunFailure {
            run_index: 2,
            reason: "timeout \"probe\"".to_string(),
        }],
    );
    assert_eq!(rep.requested_runs, 2);
    assert_eq!(rep.playable_us.count, 1);
    assert_eq!(rep.failures.len(), 1);
    let full = BenchReport {
        host: HostInfo::collect(),
        mode: "headless".to_string(),
        resolution: "1920x1080".to_string(),
        seed: 2026,
        radius_h: 2,
        radius_v: 1,
        chunk_size: [16, 16, 16],
        runs: 2,
        explore_secs: 1,
        explore_runs: 0,
        threads: vec![4],
        cache_mode: "both".to_string(),
        scenarios: vec![rep],
        explores: Vec::new(),
        explore_failures: Vec::new(),
    };
    let json = to_json(&full);
    assert!(json.contains("\"failures\":[{\"run\":2,\"reason\":\"timeout \\\"probe\\\"\"}]"));
    assert!(json.contains("\"raw_playable_ms\":[2.000]"));
    let md = to_markdown(&full);
    assert!(md.contains("| new | 4 | 1/2 | 1 |"));
}

#[test]
fn parse_args_handles_standard_flags() {
    let args: Vec<String> = [
        "--mode",
        "desktop",
        "--resolution",
        "1920x1080",
        "--runs",
        "20",
        "--explore-runs",
        "2",
        "--threads",
        "1,4,auto",
        "--seed",
        "2026",
        "--radius",
        "8",
        "--explore-secs",
        "120",
        "--cache",
        "both",
        "--out",
        "a.json",
        "--md",
        "a.md",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let cfg = parse_args(&args).unwrap();
    assert_eq!(cfg.mode, BenchMode::Desktop);
    assert_eq!(cfg.resolution, [1920, 1080]);
    assert_eq!(cfg.runs, 20);
    assert_eq!(cfg.explore_runs, 2);
    assert!(cfg.threads.contains(&1));
    assert!(cfg.threads.contains(&4));
    assert_eq!(cfg.seed, 2026);
    assert_eq!(cfg.radius_h, 8);
    assert_eq!(cfg.explore_secs, 120);
    assert_eq!(cfg.cache, CacheMode::Both);
    assert_eq!(
        cfg.out_json.as_deref(),
        Some(std::path::Path::new("a.json"))
    );
    assert_eq!(cfg.out_md.as_deref(), Some(std::path::Path::new("a.md")));
}

#[test]
fn short_headless_run_keeps_zero_defects() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        max_generating: 8,
        lod: Vec::new(),
        ..StreamConfig::default()
    };
    let sample = run_explore(2026, &cfg, 1, false, Duration::from_secs(30)).unwrap();
    assert_eq!(sample.steps, 60);
    assert_eq!(
        sample.clip_through_events, 0,
        "clip detected: {:?}",
        sample.first_clip_detail
    );
    assert_eq!(
        sample.rollback_count, 0,
        "rollback detected: {:?}",
        sample.first_rollback_detail
    );
    assert!(sample.wait_loaded_us.count > 0);
}
