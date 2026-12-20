//! 桌面端滚动日志、崩溃报告目录探测与 panic 报告初始化。
//!
//! 日志默认写入存档目录下的 `logs/game.log`，崩溃报告写入 `crashes/crash-<stamp>.txt`。
//! 若启动了开发者探针，则把其遥测中枢挂接到诊断会话，以便崩溃时附带最近日志环。
//! 会话元数据仅记录是否存在种子的布尔值，严禁记录种子明文。

use mw_crashdump::{write_dump, DumpConfig};
use mw_telemetry::crash::{redact_user_paths, CrashMeta};
use mw_telemetry::hook::{DiagConfig, DiagSession, DEFAULT_LOG_ENV};
use mw_telemetry::recent_crash::{find_new_crash, mark_crash_seen};
use mw_telemetry::{Level, RecentCrash, Telemetry};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

static DIAG: OnceLock<Arc<DiagSession>> = OnceLock::new();

fn storage_root() -> PathBuf {
    crate::storage::directory().unwrap_or_else(|_| std::env::temp_dir().join("mw-game"))
}

/// 返回桌面端崩溃报告目录路径。
pub fn crash_dir() -> PathBuf {
    storage_root().join("crashes")
}

/// 启动时调用一次，安装滚动日志与全局 panic 钩子。
pub fn init() {
    let _ = DIAG.get_or_init(|| {
        let root = storage_root();
        let mut cfg = DiagConfig::new(
            root.join("logs").join("game.log"),
            root.join("crashes"),
            CrashMeta {
                version: crate::build_tag(),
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
        let session = Arc::new(DiagSession::new(cfg, None));
        let dump_cfg = DumpConfig::from_env(root.join("dumps"));
        session.set_dump_hook(Arc::new(move |stamp| match write_dump(&dump_cfg, stamp) {
            Ok(path) => path,
            Err(err) => {
                eprintln!("写入内存转储失败：{}", redact_user_paths(&err.to_string()));
                None
            }
        }));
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

/// 回填当前会话是否存在世界种子（仅布尔值，严禁传入或记录种子值）。
pub fn set_has_seed(has_seed: bool) {
    if let Some(session) = DIAG.get() {
        session.set_has_seed(has_seed);
    }
}

/// 回填当前会话已启用的模块标识列表。
pub fn set_modules(modules: Vec<String>) {
    if let Some(session) = DIAG.get() {
        session.set_modules(modules);
    }
}

/// 一次性回填世界会话诊断元数据（`mode` 为 `local`、`remote` 或 `none`；不含种子明文）。
pub fn set_world_meta(mode: &str, has_seed: bool, modules: Vec<String>) {
    set_extra("world_mode", mode);
    set_has_seed(has_seed);
    set_modules(modules);
}

/// 检测崩溃目录中是否存在尚未被关闭的新崩溃报告。
pub fn latest_new_crash() -> Option<RecentCrash> {
    find_new_crash(&crash_dir())
}

/// 将指定崩溃报告标记为已阅/已关闭，避免下次启动重复提示。
pub fn acknowledge_crash(file_name: &str) -> std::io::Result<()> {
    mark_crash_seen(&crash_dir(), file_name)
}

/// 记录世界会话信息（如单机或联机模式），随崩溃报告输出。
pub fn set_extra(key: &str, value: &str) {
    if let Some(session) = DIAG.get() {
        session.set_extra(key, value);
    }
}

/// 写入一条桌面端诊断日志（受 `MW_LOG` 过滤器控制）。
pub fn log(level: Level, target: &str, message: &str) {
    if let Some(session) = DIAG.get() {
        session.log(level, target, message);
    }
}
