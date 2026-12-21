//! 桌面端真实窗口基准：创建指定分辨率窗口并汇总 GPU 与延迟指标。

use super::desktop_run::run_batch;
use super::write_file;
use crate::voxel_app::shell::Shell;
use mw_play::bench::{
    scenarios::prepare_saved_world,
    stats::{summarize_us, us_to_ms, HostInfo},
    stream_config, to_json, to_markdown, BenchConfig, BenchReport, CacheMode, ScenarioReport,
};
use std::path::Path;
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

struct DesktopBenchApp {
    cfg: BenchConfig,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
    result: Option<Result<(String, String), String>>,
    started: bool,
}

impl ApplicationHandler for DesktopBenchApp {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.started {
            return;
        }
        self.started = true;
        let res = Shell::open_sized(
            events,
            self.compat,
            [self.cfg.resolution[0] as f64, self.cfg.resolution[1] as f64],
        )
        .and_then(|shell| execute(&self.cfg, shell, self.tier));
        self.result = Some(res);
        events.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

pub fn run(
    cfg: &BenchConfig,
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<(), String> {
    let mut app = DesktopBenchApp {
        cfg: cfg.clone(),
        compat,
        tier,
        result: None,
        started: false,
    };
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    let (json, md) = app
        .result
        .unwrap_or_else(|| Err("桌面基准未启动窗口事件循环".to_string()))?;
    if let Some(path) = &cfg.out_json {
        write_file(path, &json)?;
    }
    if let Some(path) = &cfg.out_md {
        write_file(path, &md)?;
    }
    println!("{md}");
    Ok(())
}

pub(super) struct DesktopExtra {
    adapter: String,
    backend: String,
    pub(super) gpu_ms_samples_us: Vec<u64>,
    pub(super) input_to_present_us: Vec<u64>,
    pub(super) uploaded_peak: usize,
    pub(super) clip_events: usize,
}

pub(super) struct RunCtx<'a> {
    pub(super) shell: &'a mut Shell,
    pub(super) models: &'a mw_scene::voxel::models::Models,
    pub(super) tier: mw_graphics::voxel::pack::Tier,
    pub(super) cfg: &'a BenchConfig,
    pub(super) scfg: &'a mw_stream::StreamConfig,
    pub(super) master: Option<(&'a Path, mw_world::BlockPos, mw_world::BlockId)>,
    pub(super) cold: bool,
    pub(super) timeout: Duration,
}

fn execute(
    cfg: &BenchConfig,
    mut shell: Shell,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<(String, String), String> {
    let host = HostInfo::collect();
    let (models, problems) = crate::voxel_pack::models();
    problems.iter().for_each(|p| eprintln!("{p}"));
    let gpu_rep = shell.gpu.gpu_report().clone();
    let timeout = Duration::from_secs(cfg.timeout_secs.max(5));
    let prep_cfg = stream_config(cfg, mw_play::bench::auto_threads());
    let (master_dir, edited_pos, edited_block) = prepare_saved_world(cfg.seed, &prep_cfg, timeout)?;
    let mut scenarios = Vec::new();
    let mut extra = DesktopExtra {
        adapter: gpu_rep.name,
        backend: gpu_rep.backend,
        gpu_ms_samples_us: Vec::new(),
        input_to_present_us: Vec::new(),
        uploaded_peak: 0,
        clip_events: 0,
    };

    for &threads in &cfg.threads {
        let scfg = stream_config(cfg, threads);
        let save = Some((master_dir.path(), edited_pos, edited_block));
        let cases = [
            ("new", None, false),
            ("reopen_warm", save, false),
            ("reopen_cold", save, true),
        ];
        for (name, master, cold) in cases {
            if name == "reopen_warm" && !matches!(cfg.cache, CacheMode::Warm | CacheMode::Both) {
                continue;
            }
            if name == "reopen_cold" && !matches!(cfg.cache, CacheMode::Cold | CacheMode::Both) {
                continue;
            }
            let mut rc = RunCtx {
                shell: &mut shell,
                models: &models,
                tier,
                cfg,
                scfg: &scfg,
                master,
                cold,
                timeout,
            };
            let (s, f) = run_batch(&mut rc, &mut extra);
            scenarios.push(ScenarioReport::from_samples(name, threads, cfg.runs, &s, f));
        }
    }

    let report = BenchReport {
        host,
        mode: "desktop".to_string(),
        resolution: format!("{}x{}", cfg.resolution[0], cfg.resolution[1]),
        seed: cfg.seed,
        radius_h: cfg.radius_h,
        radius_v: cfg.radius_v,
        chunk_size: [16, 16, 16],
        runs: cfg.runs,
        explore_secs: cfg.explore_secs,
        explore_runs: 0,
        threads: cfg.threads.clone(),
        cache_mode: cfg.cache.as_str().to_string(),
        scenarios,
        explores: Vec::new(),
        explore_failures: Vec::new(),
    };
    let gpu_p = summarize_us(&extra.gpu_ms_samples_us);
    let itp_p = summarize_us(&extra.input_to_present_us);
    let mut md = to_markdown(&report);
    md.push_str(&format!(
        "\n- GPU：`{}`（`{}`），上传峰值区块：`{}`，穿地事件：`{}`\n",
        extra.adapter, extra.backend, extra.uploaded_peak, extra.clip_events
    ));
    md.push_str(&format!(
        "- GpuTimer P50/P95/P99：{:.3}/{:.3}/{:.3} ms（样本 {}）\n",
        us_to_ms(gpu_p.p50_us),
        us_to_ms(gpu_p.p95_us),
        us_to_ms(gpu_p.p99_us),
        gpu_p.count
    ));
    md.push_str(&format!(
        "- 输入到呈现 P50/P95/P99：{:.3}/{:.3}/{:.3} ms（样本 {}）\n",
        us_to_ms(itp_p.p50_us),
        us_to_ms(itp_p.p95_us),
        us_to_ms(itp_p.p99_us),
        itp_p.count
    ));
    Ok((to_json(&report), md))
}
