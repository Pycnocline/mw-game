use mw_telemetry::crash::{append_backtrace, CrashMeta, CrashReport};
use mw_telemetry::hook::{DiagConfig, DiagSession};
use mw_telemetry::{GpuInfo, SystemInfo};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn meta() -> CrashMeta {
    CrashMeta {
        version: "0.2.0".into(),
        commit: "abc1234".into(),
        extra: vec![
            ("world_mode".into(), "local".into()),
            ("note".into(), "line1\nthread: forged /home/bob/x".into()),
        ],
        ..Default::default()
    }
}

#[test]
fn report_has_commit_extras_and_gpu_details() {
    let sys = SystemInfo {
        gpu: Some(GpuInfo {
            name: "Test GPU".into(),
            vendor_id: 0x10de,
            device_id: 0x2684,
            device_type: "discrete".into(),
            backend: "dx12".into(),
            driver: "555.1".into(),
            driver_info: "build 9\nsecond".into(),
            limits: Vec::new(),
        }),
        ..Default::default()
    };
    let text = CrashReport::build(&meta(), Some(&sys), "main", None, "boom", &[]);
    assert!(text.contains("commit: abc1234\n"));
    assert!(text.contains("world_mode: local\n"));
    // 值里的换行不能冒充新字段，路径照常脱敏。
    assert!(
        text.contains("note: line1 thread: forged <HOME>\n")
            || text.contains("note: line1 thread: forged <HOME>/x\n")
    );
    assert!(!text.contains("bob"));
    assert!(text.contains("gpu: Test GPU (dx12, 555.1)"));
    assert!(text.contains("gpu_ids: 0x10de:0x2684 discrete"));
    assert!(text.contains("gpu_driver_info: build 9 second"));
}

#[test]
fn backtrace_section_is_redacted() {
    let mut text = String::from("head\n");
    append_backtrace(&mut text, "0: f\n   at /home/alice/src/a.rs:1\n1: g");
    assert!(text.contains("--- Backtrace ---\n0: f\n   at <HOME>/src/a.rs:1\n1: g\n"));
}

#[test]
fn panic_report_links_dump_and_includes_backtrace() {
    let dir = std::env::temp_dir().join(format!("mw-extras-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let cfg = DiagConfig::new(dir.join("logs/x.log"), dir.join("crashes"), meta());
    let session = Arc::new(DiagSession::new(cfg, None));
    session.set_extra("world_mode", "remote");
    session.set_extra("world_threads", "4");
    let seen: Arc<Mutex<Vec<u64>>> = Arc::default();
    let slot = Arc::clone(&seen);
    session.set_dump_hook(Arc::new(move |stamp| {
        slot.lock().unwrap().push(stamp);
        Some(PathBuf::from(format!("/somewhere/crash-{stamp}.dmp")))
    }));

    let prev = std::panic::take_hook();
    session.install_panic_hook();
    let caught = std::panic::catch_unwind(|| panic!("kaboom"));
    std::panic::set_hook(prev);
    assert!(caught.is_err());

    let stamps = seen.lock().unwrap().clone();
    assert_eq!(stamps.len(), 1);
    let file = fs::read_dir(dir.join("crashes"))
        .unwrap()
        .filter_map(|e| e.ok())
        .find(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .unwrap();
    assert_eq!(
        file.file_name().to_string_lossy(),
        format!("crash-{}.txt", stamps[0])
    );
    let text = fs::read_to_string(file.path()).unwrap();
    assert!(text.contains(&format!("memory_dump: crash-{}.dmp\n", stamps[0])));
    assert!(!text.contains("/somewhere"), "转储只记文件名，不写目录");
    assert!(text.contains("world_mode: remote\n") && !text.contains("world_mode: local"));
    assert!(text.contains("world_threads: 4\n"));
    assert!(text.contains("--- Backtrace ---"));
    let _ = fs::remove_dir_all(&dir);
}
