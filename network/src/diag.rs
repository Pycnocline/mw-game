//! 服务端滚动日志与 panic 崩溃报告初始化。
//!
//! 日志默认写入 `MW_LOG_DIR/logs/server.log`，崩溃报告原子写入
//! `MW_LOG_DIR/crashes/crash-<stamp>.txt`，并对用户目录做 `<HOME>` 脱敏。

use mw_crashdump::{write_dump, DumpConfig};
use mw_telemetry::crash::{redact_user_paths, CrashMeta};
use mw_telemetry::hook::{DiagConfig, DiagSession, DEFAULT_LOG_ENV};
use mw_telemetry::{Level, Telemetry};
use std::path::PathBuf;
use std::sync::Arc;

/// 诊断输出目录：优先读取 `MW_LOG_DIR`，否则使用系统临时目录下的 `mw-network`。
fn log_root() -> PathBuf {
    std::env::var_os("MW_LOG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mw-network"))
}

/// 初始化诊断会话、滚动日志与全局 panic 钩子。
pub(super) fn init() -> Arc<DiagSession> {
    let root = log_root();
    let mut cfg = DiagConfig::new(
        root.join("logs").join("server.log"),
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
    let session = Arc::new(DiagSession::new(cfg, Some(hub)));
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
}

/// 记录一条已脱敏的服务端诊断日志。
pub(super) fn log_info(session: &DiagSession, message: &str) {
    session.log(Level::Info, "mw_network", &redact_user_paths(message));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::Command;

    const CHILD_ENV: &str = "MW_NETWORK_TEST_CRASH_CHILD";

    #[test]
    fn crash_report_writes_atomically_with_home_redaction() {
        if std::env::var_os(CHILD_ENV).is_some() {
            let session = init();
            log_info(&session, "booting with /home/alice/world");
            panic!("boom at /home/alice/secret/save");
        }

        let dir = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        let out = Command::new(exe)
            .env(CHILD_ENV, "1")
            .env("MW_LOG_DIR", dir.path())
            .args([
                "--exact",
                "diag::tests::crash_report_writes_atomically_with_home_redaction",
                "--nocapture",
            ])
            .output()
            .unwrap();
        assert!(!out.status.success(), "child must exit non-zero on panic");

        let crash_dir = dir.path().join("crashes");
        let entries: Vec<_> = fs::read_dir(&crash_dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(entries.len(), 1, "expected one crash report: {entries:?}");
        let name = &entries[0];
        assert!(
            name.starts_with("crash-") && name.ends_with(".txt"),
            "unexpected crash filename: {name}"
        );
        let report = fs::read_to_string(crash_dir.join(name)).unwrap();
        assert!(report.contains("<HOME>"), "missing <HOME>: {report}");
        assert!(
            !report.contains("/home/alice"),
            "leaked user path: {report}"
        );

        let log_text = fs::read_to_string(dir.path().join("logs").join("server.log")).unwrap();
        assert!(log_text.contains("<HOME>"), "missing <HOME> in log");
        assert!(
            !log_text.contains("/home/alice"),
            "leaked user path in log: {log_text}"
        );
        assert!(
            log_text.contains("panic"),
            "expected panic entry in server.log: {log_text}"
        );
    }
}
