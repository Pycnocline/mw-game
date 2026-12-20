//! `--hotspots` 接线：开启 tick 热点检测，运行结束时把报告写成 JSON 文件。
//!
//! 检测器本体在 `mw-telemetry`，埋点在 `mw-runtime`；这里只管开关和落盘。

use crate::args::Options;
use mw_telemetry::Telemetry;

/// 指定了 `--hotspots` 时打开检测并设置抽样间隔。
pub(super) fn start(hub: &Telemetry, opts: &Options) {
    if opts.hotspots.is_some() {
        hub.hotspots().set_sample_every(opts.hotspots_sample);
        hub.hotspots().set_enabled(true);
    }
}

/// 写出报告文件（含上级目录）。未指定 `--hotspots` 时什么也不做。
pub(super) fn finish(hub: &Telemetry, opts: &Options) -> Result<(), String> {
    let Some(path) = &opts.hotspots else {
        return Ok(());
    };
    let text = serde_json::to_vec_pretty(&hub.hotspots().report(opts.hotspots_top))
        .map_err(|e| format!("热点报告编码失败，{e}"))?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建热点报告目录失败，{e}"))?;
    }
    std::fs::write(path, text).map_err(|e| format!("写热点报告失败，{e}"))
}
