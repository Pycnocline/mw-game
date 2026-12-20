//! 无头宿主的滚动日志与 panic 报告初始化。
//!
//! 正常运行时保持静默，不向标准输出或标准错误打印额外内容；
//! 仅在发生 panic 时向标准错误输出脱敏后的崩溃报告路径。

use mw_crashdump::{write_dump, DumpConfig};
use mw_telemetry::crash::{redact_user_paths, CrashMeta};
use mw_telemetry::hook::{DiagConfig, DiagSession, DEFAULT_LOG_ENV};
use mw_telemetry::Telemetry;
use std::path::PathBuf;
use std::sync::Arc;

/// 诊断输出目录：优先读取 `MW_LOG_DIR`，否则使用系统临时目录下的 `mw-headless`。
fn log_root() -> PathBuf {
    std::env::var_os("MW_LOG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mw-headless"))
}

/// 初始化诊断会话、滚动日志与全局 panic 钩子，同时返回遥测中枢供 `World` 绑定。
pub(super) fn init() -> (Arc<DiagSession>, Telemetry) {
    let root = log_root();
    let mut cfg = DiagConfig::new(
        root.join("logs").join("headless.log"),
        root.join("crashes"),
        CrashMeta {
            version: env!("CARGO_PKG_VERSION").into(),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            has_seed: false,
            modules: Vec::new(),
            commit: option_env!("MW_BUILD").unwrap_or_default().into(),
            ..Default::default()
        },
    );
    if let Ok(spec) = std::env::var(DEFAULT_LOG_ENV) {
        cfg.log_spec = spec;
    }
    let hub = Telemetry::new(64, 256);
    let session = Arc::new(DiagSession::new(cfg, Some(hub.clone())));
    let dump_cfg = DumpConfig::from_env(root.join("dumps"));
    session.set_dump_hook(Arc::new(move |stamp| match write_dump(&dump_cfg, stamp) {
        Ok(path) => path,
        Err(err) => {
            eprintln!("写入内存转储失败：{}", redact_user_paths(&err.to_string()));
            None
        }
    }));
    session.install_panic_hook();
    (session, hub)
}
