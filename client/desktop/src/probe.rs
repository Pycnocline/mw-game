//! 开发者探针接线：把渲染器的显卡参数和主循环的帧时间交给 `mw-telemetry`。
//!
//! 用 `--probe` 启动（或设环境变量 `MW_PROBE=1`，或在设置里打开“开发者探针”）后，本机回环地址上开放只读探针，
//! 外置工具 `mw-mcp` 据此动态读取帧率、分段耗时、日志和硬件参数。退出时写出报告。

use mw_graphics::Renderer;
use mw_telemetry::{
    analyze::SpanRow, probe::Probe, threads::ThreadCpu, FrameStats, GpuInfo, Level, Telemetry,
};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub struct Dev {
    pub hub: Telemetry,
    probe: Mutex<Option<Probe>>,
    /// 最近一帧各绘制步骤的显卡耗时，毫秒。
    passes: Mutex<Vec<(&'static str, f32)>>,
}

static DEV: OnceLock<Dev> = OnceLock::new();

pub fn enabled(args: &[std::ffi::OsString]) -> bool {
    args.iter().any(|a| a == "--probe")
        || std::env::var_os("MW_PROBE").is_some()
        || crate::storage::load_settings().0.dev_probe
}

/// 启动时调用一次；未开启探针时什么也不做，之后各处的接线调用都是空操作。
pub fn init(on: bool) {
    if on {
        let _ = DEV.set(Dev::start());
        crate::trace::start();
    }
}

fn get() -> Option<&'static Dev> {
    DEV.get()
}

/// 每轮完成展示后封存本帧。仅填充快照时不调用，耗时并入下次展示。
pub fn frame() {
    if let Some(d) = get() {
        d.hub.frame();
        crate::trace::frame();
    }
}

/// 窗口创建渲染器后调用，记录显卡参数。
pub fn attach_gpu(gpu: &Renderer) {
    if let Some(d) = get() {
        d.attach_gpu(gpu);
    }
}

/// 给闭包计时并记入当前帧，没有探针时直接执行。
pub fn timed<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    match get() {
        Some(d) => {
            let _span = d.hub.span(name);
            let _zone = mw_telemetry::trace::Span::named(name);
            f()
        }
        None => f(),
    }
}

pub fn gauges(
    chunks: usize,
    meshes: usize,
    gpu: &Renderer,
    net: Option<std::sync::Arc<mw_net::Traffic>>,
) {
    if let Some(d) = get() {
        if let Some(ms) = gpu.gpu_ms() {
            d.hub.gauge("gpu.frame_ms", f64::from(ms));
        }
        // 名字按绘制顺序存一份给面板，数值同时进量表供外置工具读取。
        let passes = gpu.gpu_passes();
        for p in passes {
            d.hub.gauge(&format!("gpu.{}_ms", p.name), f64::from(p.ms));
        }
        if let Ok(mut last) = d.passes.lock() {
            last.clear();
            last.extend(passes.iter().map(|p| (p.name, p.ms)));
        }
        d.hub.gauge("world.chunks_loaded", chunks as f64);
        d.hub.gauge("world.live_meshes", meshes as f64);
        crate::trace::sample(chunks, meshes, gpu, net);
    }
}

/// 渲染器 `draw` 各阶段的耗时，帧时间里没有被分段计到的部分多半在这里。
pub fn draw_times(t: mw_graphics::DrawTimes) {
    if let Some(d) = get() {
        for (name, ms) in [
            ("draw.acquire", t.acquire),
            ("draw.scene", t.scene),
            ("draw.hud", t.hud),
            ("draw.submit", t.submit),
            ("draw.present", t.present),
            ("draw.scene.cull", t.detail.cull),
            ("draw.scene.sort", t.detail.sort),
            ("draw.scene.batch", t.detail.batch),
            ("draw.scene.write", t.detail.write),
            ("draw.hud.mesh", t.detail.hud_mesh),
            ("draw.hud.upload", t.detail.hud_upload),
            ("draw.hud.record", t.detail.hud_record),
        ] {
            d.hub.add_span(name, (ms * 1000.) as u64);
        }
    }
}

/// 游戏一步里各部分的耗时（`update.<部分>`），加上 `update.extras`：
/// 一帧 `update` 总耗时里不在这些部分里的，如打开界面、手持物品的使用。
pub fn step_times(parts: &[(&'static str, std::time::Duration)], total: std::time::Duration) {
    let Some(d) = get() else { return };
    const NAMES: [(&str, &str); 20] = [
        ("input", "update.input"),
        ("hunger", "update.hunger"),
        ("player", "update.player"),
        ("life", "update.life"),
        ("edit", "update.edit"),
        ("streamer", "update.streamer"),
        ("conduits", "update.conduits"),
        ("events", "update.events.pipes"),
        ("events.thermal", "update.events.thermal"),
        ("fall", "update.fall"),
        ("industry", "update.industry"),
        ("industry.orders", "update.industry.orders"),
        ("industry.solve", "update.industry.solve"),
        ("industry.event_limits", "update.industry.event_limits"),
        ("industry.clients", "update.industry.clients"),
        ("industry.advance", "update.industry.advance"),
        ("events.machines", "update.events.machines"),
        ("disks", "update.disks"),
        ("loose", "update.loose"),
        ("save", "update.save"),
    ];
    let mut sum = std::time::Duration::ZERO;
    let mut events = std::time::Duration::ZERO;
    for (name, time) in parts {
        if matches!(*name, "events" | "events.thermal") {
            events += *time;
        }
        if !name.starts_with("industry.") {
            sum += *time;
        }
        if let Some((_, span)) = NAMES.iter().find(|(n, _)| n == name) {
            d.hub.add_span(span, time.as_micros() as u64);
        }
    }
    d.hub.add_span("update.events", events.as_micros() as u64);
    d.hub.add_span(
        "update.extras",
        total.saturating_sub(sum).as_micros() as u64,
    );
}

/// 退出时写出完整报告并关闭探针，返回报告路径。
pub fn finish() -> Option<PathBuf> {
    let d = get()?;
    d.probe.lock().ok()?.take()?;
    let path = mw_telemetry::probe::default_dir().join("last-report.json");
    mw_telemetry::probe::write_report(&d.hub, &path)
        .ok()
        .map(|_| path)
}

impl Dev {
    fn start() -> Self {
        let hub = Telemetry::new(4096, 2000);
        crate::diag::attach_hub(hub.clone());
        hub.set_extra("version", &crate::build_tag());
        hub.set_extra(
            "profile",
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            },
        );
        let port = std::env::var("MW_PROBE_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let ext = crate::agent::extension();
        let control = ext.is_some();
        let probe = Probe::start_with(
            hub.clone(),
            port,
            &mw_telemetry::probe::default_dir(),
            ext,
            "desktop",
            control,
        )
        .map_err(|e| eprintln!("探针启动失败：{e}"))
        .ok();
        if let Some(p) = &probe {
            hub.log(Level::Info, "probe", &format!("探针监听 {}", p.addr));
        }
        Self {
            hub,
            probe: Mutex::new(probe),
            passes: Mutex::default(),
        }
    }

    fn attach_gpu(&self, gpu: &Renderer) {
        let r = gpu.gpu_report();
        self.hub.set_gpu(GpuInfo {
            name: r.name.clone(),
            vendor_id: r.vendor_id,
            device_id: r.device_id,
            device_type: r.device_type.clone(),
            backend: r.backend.clone(),
            driver: r.driver.clone(),
            driver_info: r.driver_info.clone(),
            limits: r.details.clone(),
        });
    }
}

/// F6 面板要显示的数据快照。
#[derive(Clone)]
pub struct PanelData {
    pub stats: FrameStats,
    /// 最近各帧的帧时间，毫秒，旧到新。
    pub frame_ms: Vec<f32>,
    pub spans: Vec<SpanRow>,
    pub threads: Vec<ThreadCpu>,
    pub gpu_ms: Option<f64>,
    /// 各绘制步骤的显卡耗时，毫秒，按绘制顺序；显卡不支持时为空。
    pub gpu_passes: Vec<(&'static str, f32)>,
    pub hardware: Vec<String>,
}

static PANEL: Mutex<Option<(std::time::Instant, PanelData)>> = Mutex::new(None);

/// 探针没开时返回 `None`。数据每 0.25 秒重算一次，面板每帧调用也很便宜。
pub fn panel() -> Option<PanelData> {
    let d = get()?;
    let mut cache = PANEL.lock().ok()?;
    if let Some((at, data)) = cache.as_ref() {
        if at.elapsed() < std::time::Duration::from_millis(250) {
            return Some(data.clone());
        }
    }
    let frames = d.hub.recent_frames(240);
    let data = PanelData {
        stats: d.hub.stats(240),
        frame_ms: frames.iter().map(|f| f.dt_us as f32 / 1000.).collect(),
        spans: mw_telemetry::analyze::breakdown_rows(&frames),
        threads: d.hub.threads(),
        gpu_ms: d.hub.gauge_value("gpu.frame_ms"),
        gpu_passes: d.passes.lock().map(|p| p.clone()).unwrap_or_default(),
        hardware: hardware_lines(&d.hub),
    };
    *cache = Some((std::time::Instant::now(), data.clone()));
    Some(data)
}

fn hardware_lines(hub: &Telemetry) -> Vec<String> {
    let s = hub.system();
    let cores = s
        .cpu_physical
        .map_or(format!("{} 线程", s.cpu_logical), |p| {
            format!("{p} 核 {} 线程", s.cpu_logical)
        });
    let mhz = s
        .cpu_max_mhz
        .map_or(String::new(), |m| format!(" · {m} MHz"));
    let mem = s
        .mem_total_kb
        .map_or(String::new(), |k| format!(" · 内存 {} MB", k / 1024));
    let mut out = vec![
        format!("CPU {} · {cores}{mhz}{mem}", s.cpu_model),
        format!("系统 {} {} {}", s.os, s.os_version, s.arch),
    ];
    if let Some(g) = &s.gpu {
        out.push(format!(
            "GPU {} · {} · {}",
            g.name, g.backend, g.device_type
        ));
        out.push(format!("驱动 {} {}", g.driver, g.driver_info));
    }
    out
}

/// 重叠帧分别记录模拟、暴露的等待和调度交接。update 与 render 存在重叠，不可相加。
pub fn frame_join(timing: mw_play::FrameTiming, elapsed: std::time::Duration) {
    if let Some(d) = get() {
        let handoff = elapsed.saturating_sub(timing.presentation + timing.wait);
        let update = timing.simulation + handoff;
        d.hub.add_span("update", update.as_micros() as u64);
        d.hub
            .add_span("frame.simulation", timing.simulation.as_micros() as u64);
        d.hub.add_span("frame.wait", timing.wait.as_micros() as u64);
    }
}
