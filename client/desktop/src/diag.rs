//! 桌面端滚动日志与 panic 报告初始化。
//!
//! 日志默认写入存档目录下的 `logs/game.log`，崩溃报告写入 `crashes/crash-<stamp>.txt`。
//! 若启动了开发者探针，则把其遥测中枢挂接到诊断会话，以便崩溃时附带最近日志环。

use mw_telemetry::crash::CrashMeta;
use mw_telemetry::hook::{DiagConfig, DiagSession, DEFAULT_LOG_ENV};
use mw_telemetry::{Level, Telemetry};
use std::sync::{Arc, OnceLock};

static DIAG: OnceLock<Arc<DiagSession>> = OnceLock::new();

/// 启动时调用一次，安装滚动日志与全局 panic 钩子。
pub fn init() {
    let _ = DIAG.get_or_init(|| {
        let root =
            crate::storage::directory().unwrap_or_else(|_| std::env::temp_dir().join("mw-game"));
        let mut cfg = DiagConfig::new(
            root.join("logs").join("game.log"),
            root.join("crashes"),
            CrashMeta {
                version: crate::build_tag(),
                os: std::env::consts::OS.into(),
                arch: std::env::consts::ARCH.into(),
                has_seed: false,
                modules: Vec::new(),
            },
        );
        if let Ok(spec) = std::env::var(DEFAULT_LOG_ENV) {
            cfg.log_spec = spec;
        }
        let session = Arc::new(DiagSession::new(cfg, None));
        session.install_panic_hook();
        session
    });
}

/// 绑定开发者探针的遥测中枢，供崩溃报告读取最近日志与硬件摘要。
pub fn attach_hub(hub: Telemetry) {
    if let Some(session) = DIAG.get() {
        session.attach_hub(hub);
    }
}

/// 写入一条桌面端诊断日志（受 `MW_LOG` 过滤器控制）。
#[allow(dead_code)]
pub fn log(level: Level, target: &str, message: &str) {
    if let Some(session) = DIAG.get() {
        session.log(level, target, message);
    }
}
