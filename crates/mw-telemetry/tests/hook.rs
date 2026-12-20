use mw_telemetry::crash::{redact_user_paths, CrashMeta};
use mw_telemetry::hook::{
    build_crash_from_panic, format_panic_location, panic_payload_message, parse_log_filter,
    record_panic_report, DiagConfig, DiagSession,
};
use mw_telemetry::{Level, Telemetry};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);
static HOOK_LOCK: Mutex<()> = Mutex::new(());

fn temp_dir(label: &str) -> PathBuf {
    let n = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mw-hook-{}-{}-{n}", std::process::id(), label));
    let _ = fs::remove_dir_all(&dir);
    dir
}

type PanicHook = Box<dyn Fn(&std::panic::PanicHookInfo<'_>) + Sync + Send + 'static>;

struct HookGuard {
    prev: Option<PanicHook>,
}

impl HookGuard {
    fn capture() -> Self {
        Self {
            prev: Some(std::panic::take_hook()),
        }
    }
}

impl Drop for HookGuard {
    fn drop(&mut self) {
        if let Some(prev) = self.prev.take() {
            std::panic::set_hook(prev);
        }
    }
}

#[test]
fn parse_log_filter_defaults_to_info_and_handles_invalid() {
    let none = parse_log_filter(None);
    assert_eq!(none.default_level(), Level::Info);
    assert!(none.allows("mw_runtime", Level::Info));
    assert!(!none.allows("mw_runtime", Level::Debug));

    let invalid = parse_log_filter(Some("not_a_level"));
    assert_eq!(invalid.default_level(), Level::Info);

    let custom = parse_log_filter(Some("warn,mw_save=debug"));
    assert_eq!(custom.default_level(), Level::Warn);
    assert!(custom.allows("mw_save::chunk", Level::Debug));
    assert!(!custom.allows("mw_runtime", Level::Info));
}

#[test]
fn diag_session_filters_logs_and_reads_hub_ring() {
    let dir = temp_dir("session");
    let log_path = dir.join("logs").join("host.log");
    let hub = Telemetry::new(16, 32);
    let mut cfg = DiagConfig::new(
        &log_path,
        dir.join("crashes"),
        CrashMeta {
            version: "0.2.0".into(),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            has_seed: false,
            modules: vec!["base:power".into()],
            ..Default::default()
        },
    );
    cfg.log_spec = "warn,mw_save=debug".into();
    let session = DiagSession::new(cfg, Some(hub));
    session.set_has_seed(true);
    session.set_modules(vec!["base:power".into(), "base:machine".into()]);
    session.log(Level::Info, "mw_runtime", "ignored by file filter");
    session.log(Level::Debug, "mw_save", "kept in file");
    session.log(Level::Error, "mw_save", "boom /home/alice/world");

    let text = fs::read_to_string(&log_path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("[DEBUG] [mw_save]"));
    assert!(lines[1].contains("[ERROR] [mw_save]"));
    assert_eq!(session.recent_logs().len(), 3);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn panic_hook_writes_redacted_crash_report_and_chains_previous() {
    let _serial = HOOK_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _restore = HookGuard::capture();
    let dir = temp_dir("panic");
    let log_path = dir.join("logs").join("host.log");
    let crash_dir = dir.join("crashes");
    let hub = Telemetry::new(16, 32);
    hub.log(Level::Warn, "mw_save", "loaded /home/alice/saves/w1");

    let cfg = DiagConfig::new(
        &log_path,
        &crash_dir,
        CrashMeta {
            version: "0.2.0".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            has_seed: true,
            modules: vec!["base:power".into()],
            ..Default::default()
        },
    );
    let session = Arc::new(DiagSession::new(cfg, Some(hub)));

    let chained = Arc::new(AtomicBool::new(false));
    let chained_flag = Arc::clone(&chained);
    let captured_msg = Arc::new(Mutex::new(String::new()));
    let captured_loc = Arc::new(Mutex::new(None));
    let captured_report = Arc::new(Mutex::new(String::new()));
    let captured_path = Arc::new(Mutex::new(PathBuf::new()));
    let msg_slot = Arc::clone(&captured_msg);
    let loc_slot = Arc::clone(&captured_loc);
    let report_slot = Arc::clone(&captured_report);
    let path_slot = Arc::clone(&captured_path);
    let direct_dir = crash_dir.join("direct");

    std::panic::set_hook(Box::new(move |info| {
        chained_flag.store(true, Ordering::SeqCst);
        *msg_slot.lock().unwrap() = panic_payload_message(info);
        *loc_slot.lock().unwrap() = format_panic_location(info);
        let meta = CrashMeta {
            version: "0.2.0".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            has_seed: true,
            modules: vec!["base:power".into()],
            ..Default::default()
        };
        *report_slot.lock().unwrap() = build_crash_from_panic(&meta, None, info, &[]);
        *path_slot.lock().unwrap() = record_panic_report(&direct_dir, 42, &meta, None, info, &[])
            .expect("write direct report");
    }));

    session.install_panic_hook();

    let caught = std::panic::catch_unwind(|| {
        panic!("failed opening /home/alice/secret.dat");
    });
    assert!(caught.is_err());
    assert!(chained.load(Ordering::SeqCst), "previous hook must run");
    assert_eq!(
        *captured_msg.lock().unwrap(),
        "failed opening /home/alice/secret.dat"
    );
    assert!(captured_loc
        .lock()
        .unwrap()
        .as_deref()
        .is_some_and(|l| l.contains("hook.rs")));
    let direct_report = captured_report.lock().unwrap().clone();
    assert!(!direct_report.contains("alice"));
    assert!(direct_report.contains("<HOME>/secret.dat"));
    let direct_path = captured_path.lock().unwrap().clone();
    assert_eq!(direct_path, crash_dir.join("direct").join("crash-42.txt"));
    assert!(direct_path.is_file());

    let files: Vec<_> = fs::read_dir(&crash_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    assert_eq!(files.len(), 1);
    let report = fs::read_to_string(&files[0]).unwrap();
    assert!(report.contains("has_seed: true"));
    assert!(report.contains("modules: base:power"));
    assert!(report.contains("loaded <HOME>/saves/w1"));
    assert!(report.contains("failed opening <HOME>/secret.dat"));
    assert!(!report.contains("alice"));

    let redacted_path = redact_user_paths("/home/alice/crashes/crash-42.txt");
    assert_eq!(redacted_path, "<HOME>/crashes/crash-42.txt");

    let log_text = fs::read_to_string(&log_path).unwrap();
    assert!(log_text.contains("[ERROR] [panic]"));
    assert!(!log_text.contains("alice"));
    let _ = fs::remove_dir_all(&dir);
}
