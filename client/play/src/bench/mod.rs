//! ADR 0005 加载速度与连续探索基准运行器（无图形，可被桌面端复用）。

pub mod args;
pub mod cache;
pub mod explore;
pub mod markdown;
pub mod probe;
pub mod report;
pub mod scenarios;
pub mod stats;

#[cfg(test)]
mod tests;

pub use args::{auto_threads, parse_args, BenchConfig, BenchMode, CacheMode};
pub use explore::{run_explore, ExploreSample};
pub use markdown::to_markdown;
use mw_stream::StreamConfig;
pub use report::{to_json, BenchReport, RunFailure, ScenarioReport};
pub use scenarios::EnterSample;
pub use stats::{percentile_us, summarize_us, us_to_ms, HostInfo, Percentiles};
use std::time::Duration;

/// 构造指定线程数的流式加载配置。
pub fn stream_config(cfg: &BenchConfig, threads: usize) -> StreamConfig {
    let threads = threads.max(1);
    StreamConfig {
        radius_h: cfg.radius_h,
        radius_v: cfg.radius_v,
        threads,
        max_generating: threads * 4,
        lod: Vec::new(),
        ..StreamConfig::default()
    }
}

/// 执行无图形 ADR 0005 基准并生成报告。
pub fn run_headless(cfg: &BenchConfig) -> Result<BenchReport, String> {
    let host = HostInfo::collect();
    let timeout = Duration::from_secs(cfg.timeout_secs.max(5));
    let mut scenarios = Vec::new();
    let mut explores = Vec::new();
    let mut explore_failures = Vec::new();

    let prep_cfg = stream_config(cfg, auto_threads());
    let (master_dir, edited_pos, edited_block) =
        scenarios::prepare_saved_world(cfg.seed, &prep_cfg, timeout)?;

    for &threads in &cfg.threads {
        let scfg = stream_config(cfg, threads);
        eprintln!(
            "[bench] threads={threads} new (runs={}, seed={}, r={}/{})",
            cfg.runs, cfg.seed, cfg.radius_h, cfg.radius_v
        );
        let (samples, failures) = collect_enter(cfg.runs, || {
            scenarios::run_enter_once(None, false, cfg.seed, &scfg, timeout)
        });
        scenarios.push(ScenarioReport::from_samples(
            "new", threads, cfg.runs, &samples, failures,
        ));

        if matches!(cfg.cache, CacheMode::Warm | CacheMode::Both) {
            eprintln!("[bench] threads={threads} reopen_warm (runs={})", cfg.runs);
            let (samples, failures) = collect_enter(cfg.runs, || {
                scenarios::run_enter_once(
                    Some((master_dir.path(), edited_pos, edited_block)),
                    false,
                    cfg.seed,
                    &scfg,
                    timeout,
                )
            });
            scenarios.push(ScenarioReport::from_samples(
                "reopen_warm",
                threads,
                cfg.runs,
                &samples,
                failures,
            ));
        }

        if matches!(cfg.cache, CacheMode::Cold | CacheMode::Both) {
            eprintln!("[bench] threads={threads} reopen_cold (runs={})", cfg.runs);
            let (samples, failures) = collect_enter(cfg.runs, || {
                scenarios::run_enter_once(
                    Some((master_dir.path(), edited_pos, edited_block)),
                    true,
                    cfg.seed,
                    &scfg,
                    timeout,
                )
            });
            scenarios.push(ScenarioReport::from_samples(
                "reopen_cold",
                threads,
                cfg.runs,
                &samples,
                failures,
            ));
        }

        for er in 0..cfg.explore_runs {
            eprintln!(
                "[bench] threads={threads} explore run {}/{} ({}s, paced={})",
                er + 1,
                cfg.explore_runs,
                cfg.explore_secs,
                cfg.paced_realtime
            );
            match run_explore(
                cfg.seed,
                &scfg,
                cfg.explore_secs,
                cfg.paced_realtime,
                timeout,
            ) {
                Ok(sample) => explores.push(sample),
                Err(msg) => explore_failures.push((threads, msg)),
            }
        }
    }

    Ok(BenchReport {
        host,
        mode: cfg.mode.as_str().to_string(),
        resolution: format!("{}x{}", cfg.resolution[0], cfg.resolution[1]),
        seed: cfg.seed,
        radius_h: cfg.radius_h,
        radius_v: cfg.radius_v,
        chunk_size: [16, 16, 16],
        runs: cfg.runs,
        explore_secs: cfg.explore_secs,
        explore_runs: cfg.explore_runs,
        threads: cfg.threads.clone(),
        cache_mode: cfg.cache.as_str().to_string(),
        scenarios,
        explores,
        explore_failures,
    })
}

fn collect_enter(
    runs: usize,
    mut f: impl FnMut() -> Result<EnterSample, String>,
) -> (Vec<EnterSample>, Vec<RunFailure>) {
    let mut ok = Vec::with_capacity(runs);
    let mut fail = Vec::new();
    for i in 0..runs {
        match f() {
            Ok(s) => ok.push(s),
            Err(reason) => fail.push(RunFailure {
                run_index: i + 1,
                reason,
            }),
        }
    }
    (ok, fail)
}
