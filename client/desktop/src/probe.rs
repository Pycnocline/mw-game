//! 开发者探针接线：把渲染器的显卡参数和主循环的帧时间交给 `mw-telemetry`。
//!
//! 用 `--probe` 启动（或设环境变量 `MW_PROBE=1`，或在设置里打开“开发者探针”）后，本机回环地址上开放只读探针，
//! 外置工具 `mw-mcp` 据此动态读取帧率、分段耗时、日志和硬件参数。退出时写出报告。

use mw_graphics::Renderer;
use mw_telemetry::{probe::Probe, GpuInfo, Level, Telemetry};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub struct Dev {
    pub hub: Telemetry,
    probe: Mutex<Option<Probe>>,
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
    }
}

fn get() -> Option<&'static Dev> {
    DEV.get()
}

/// 每帧开头调用。
pub fn frame() {
    if let Some(d) = get() {
        d.hub.frame();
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
            f()
        }
        None => f(),
    }
}

pub fn gauges(chunks: usize, meshes: usize, gpu_ms: Option<f32>) {
    if let Some(d) = get() {
        if let Some(ms) = gpu_ms {
            d.hub.gauge("gpu.frame_ms", f64::from(ms));
        }
        d.hub.gauge("world.chunks_loaded", chunks as f64);
        d.hub.gauge("world.live_meshes", meshes as f64);
    }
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
        let probe = Probe::start(hub.clone(), port, &mw_telemetry::probe::default_dir())
            .map_err(|e| eprintln!("探针启动失败：{e}"))
            .ok();
        if let Some(p) = &probe {
            hub.log(Level::Info, "probe", &format!("探针监听 {}", p.addr));
        }
        Self {
            hub,
            probe: Mutex::new(probe),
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
