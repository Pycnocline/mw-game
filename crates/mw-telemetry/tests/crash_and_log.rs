use mw_telemetry::crash::{redact_user_paths, write_crash_file, CrashMeta, CrashReport};
use mw_telemetry::file_log::{LogFilter, RollingFileLog};
use mw_telemetry::{GpuInfo, Level, LogEntry, SystemInfo};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let n = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-diag-{}-{}-{n}", std::process::id(), label));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn entry(seq: u64, level: Level, target: &str, message: &str) -> LogEntry {
    LogEntry {
        seq,
        t_ms: seq * 10,
        level,
        target: target.into(),
        message: message.into(),
    }
}

#[test]
fn log_filter_parse_and_longest_prefix() {
    let empty = LogFilter::parse("").unwrap();
    assert_eq!(empty.default_level(), Level::Info);
    assert!(empty.allows("any", Level::Info));
    assert!(!empty.allows("any", Level::Debug));

    let f = LogFilter::parse("WARN, mw=error, mw_save=Debug, mw_save::io=trace").unwrap();
    assert_eq!(f.default_level(), Level::Warn);
    assert!(f.allows("other", Level::Warn));
    assert!(!f.allows("other", Level::Info));
    assert!(f.allows("mw_net", Level::Error));
    assert!(!f.allows("mw_net", Level::Warn));
    assert!(f.allows("mw_save::header", Level::Debug));
    assert!(!f.allows("mw_save::header", Level::Trace));
    assert!(f.allows("mw_save::io::reader", Level::Trace));

    let warn_alias = LogFilter::parse("warning").unwrap();
    assert_eq!(warn_alias.default_level(), Level::Warn);

    assert!(LogFilter::parse("=debug").is_err());
    assert!(LogFilter::parse("mw_save=verbose").is_err());
}

#[test]
fn rolling_file_log_rotates_and_caps_backups() {
    let dir = temp_dir("rotate");
    let log_path = dir.join("logs").join("game.log");
    {
        let mut log = RollingFileLog::open(&log_path, 40, 2).unwrap();
        for i in 0..8 {
            log.write_line(&format!("line-{i:02}-abcdefghijkl"))
                .unwrap();
        }
    }
    let b1 = dir.join("logs").join("game.log.1");
    let b2 = dir.join("logs").join("game.log.2");
    let b3 = dir.join("logs").join("game.log.3");
    assert!(log_path.exists());
    assert!(b1.exists());
    assert!(b2.exists());
    assert!(!b3.exists());

    // 重新打开应继续遵守现有大小并触发轮转。
    {
        let mut log = RollingFileLog::open(&log_path, 40, 2).unwrap();
        log.write_line("after-reopen-0123456789abcdef").unwrap();
    }
    assert!(b2.exists());
    assert!(!b3.exists());
    let cur = fs::read_to_string(&log_path).unwrap();
    assert!(cur.contains("after-reopen"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rolling_file_log_respects_filter_and_escapes_newlines() {
    let dir = temp_dir("filter");
    let log_path = dir.join("app.log");
    let filter = LogFilter::parse("warn,mw_save=debug").unwrap();
    {
        let mut log = RollingFileLog::open(&log_path, 1024, 2).unwrap();
        assert!(!log
            .write_entry(&filter, &entry(1, Level::Info, "core", "skip"))
            .unwrap());
        assert!(log
            .write_entry(
                &filter,
                &entry(2, Level::Debug, "mw_save::chunk", "a\nb\rc")
            )
            .unwrap());
        assert!(log
            .write_entry(&filter, &entry(3, Level::Error, "core", "boom"))
            .unwrap());
    }
    let text = fs::read_to_string(&log_path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("[DEBUG] [mw_save::chunk] #2 a\\nb\\rc"));
    assert!(lines[1].contains("[ERROR] [core] #3 boom"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn redact_user_paths_handles_all_platforms() {
    assert_eq!(
        redact_user_paths("open /home/alice/saves/w1 failed"),
        "open <HOME>/saves/w1 failed"
    );
    assert_eq!(redact_user_paths("/home/alice"), "<HOME>");
    assert_eq!(redact_user_paths("/home/"), "/home/");
    assert_eq!(redact_user_paths("/home/../etc"), "/home/../etc");
    assert_eq!(
        redact_user_paths("/Users/Bob/Library/Application Support/mw"),
        "<HOME>/Library/Application Support/mw"
    );
    assert_eq!(redact_user_paths("/Users/"), "/Users/");
    assert_eq!(
        redact_user_paths(r"C:\Users\Charlie\AppData\Local\mw"),
        r"<HOME>\AppData\Local\mw"
    );
    assert_eq!(
        redact_user_paths(r"c:\users\Charlie\file.rs:12"),
        r"<HOME>\file.rs:12"
    );
    assert_eq!(
        redact_user_paths("D:/Users/Dana/world/meta.json"),
        "<HOME>/world/meta.json"
    );
    assert_eq!(redact_user_paths(r"C:\Users\"), r"C:\Users\");
    assert_eq!(
        redact_user_paths("err=/home/alice/中文/a.rs and /Users/bob/b.rs"),
        "err=<HOME>/中文/a.rs and <HOME>/b.rs"
    );
}

#[test]
fn crash_report_redacts_and_omits_privacy() {
    let meta = CrashMeta {
        version: "0.1.0".into(),
        os: "linux".into(),
        arch: "x86_64".into(),
        has_seed: true,
        modules: vec!["mw-runtime".into(), "mw-save".into()],
        ..Default::default()
    };
    let sys = SystemInfo {
        os_version: "Ubuntu 24.04".into(),
        cpu_model: "Test CPU".into(),
        cpu_logical: 8,
        mem_total_kb: Some(16 * 1024 * 1024),
        gpu: Some(GpuInfo {
            name: "Test GPU".into(),
            backend: "vulkan".into(),
            driver: "mesa".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let logs = vec![entry(
        7,
        Level::Error,
        "mw_save",
        r"cannot read C:\Users\Secret\world.dat",
    )];
    let report = CrashReport::build(
        &meta,
        Some(&sys),
        "worker-/home/alice",
        Some("/Users/Bob/src/main.rs:42"),
        "panic reading /home/alice/saves/w1",
        &logs,
    );
    assert!(report.contains("version: 0.1.0"));
    assert!(report.contains("has_seed: true"));
    assert!(report.contains("modules: mw-runtime, mw-save"));
    assert!(report.contains("memory_total_mb: 16384"));
    assert!(report.contains("gpu: Test GPU (vulkan, mesa)"));
    assert!(!report.contains("alice"));
    assert!(!report.contains("Bob"));
    assert!(!report.contains("Secret"));
    assert!(report.contains("worker-<HOME>"));
    assert!(report.contains("location: <HOME>/src/main.rs:42"));
    assert!(report.contains("message: panic reading <HOME>/saves/w1"));
    assert!(report.contains(r"cannot read <HOME>\world.dat"));
}

#[test]
fn write_crash_file_creates_dir_and_overwrites() {
    let dir = temp_dir("crash-file").join("nested");
    let first = write_crash_file(&dir, 1700000001, "report-1").unwrap();
    assert_eq!(first, dir.join("crash-1700000001.txt"));
    assert_eq!(fs::read_to_string(&first).unwrap(), "report-1");
    assert!(!dir.join(".crash-1700000001.tmp").exists());

    let second = write_crash_file(&dir, 1700000001, "report-2").unwrap();
    assert_eq!(second, first);
    assert_eq!(fs::read_to_string(&second).unwrap(), "report-2");
    assert!(!dir.join(".crash-1700000001.tmp").exists());
    let _ = fs::remove_dir_all(dir.parent().unwrap());
}
