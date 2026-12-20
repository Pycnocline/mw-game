use mw_telemetry::crash::{write_crash_file, CrashMeta, CrashReport};
use mw_telemetry::recent_crash::{find_new_crash, mark_crash_seen, parse_crash_stamp};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(name: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("mw-recent-crash-{name}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn parses_only_strict_crash_file_names() {
    assert_eq!(parse_crash_stamp("crash-1700000000.txt"), Some(1700000000));
    assert_eq!(parse_crash_stamp("crash-0.txt"), Some(0));
    assert_eq!(parse_crash_stamp(".crash-10.tmp"), None);
    assert_eq!(parse_crash_stamp("../crash-10.txt"), None);
    assert_eq!(parse_crash_stamp("crash-abc.txt"), None);
    assert_eq!(parse_crash_stamp("crash-.txt"), None);
}

#[test]
fn detects_new_crash_acknowledges_it_and_never_includes_seed_value() {
    let dir = temp_dir("detect");
    assert_eq!(find_new_crash(&dir), None);

    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(".crash-999.tmp"), "ignored").unwrap();
    assert_eq!(find_new_crash(&dir), None);

    let meta = CrashMeta {
        version: "0.2.0".into(),
        os: "linux".into(),
        arch: "x86_64".into(),
        has_seed: true,
        modules: vec!["base:chests".into(), "base:furnaces".into()],
        ..Default::default()
    };
    let body = CrashReport::build(
        &meta,
        None,
        "main",
        Some("/home/alice/src/main.rs:10:1"),
        "boom at /home/alice/world",
        &[],
    );
    assert!(!body.contains("987654321"));
    assert!(body.contains("has_seed: true"));
    assert!(body.contains("modules: base:chests, base:furnaces"));

    write_crash_file(&dir, 100, &body).unwrap();
    let found = find_new_crash(&dir).expect("should detect new crash");
    assert_eq!(found.file_name, "crash-100.txt");
    assert!(!found.report.contains("alice"));
    assert!(found.report.contains("<HOME>/world"));

    mark_crash_seen(&dir, &found.file_name).unwrap();
    assert_eq!(find_new_crash(&dir), None);

    // 较新的崩溃报告仍应触发横幅。
    write_crash_file(&dir, 200, &body).unwrap();
    let newer = find_new_crash(&dir).expect("should detect newer crash");
    assert_eq!(newer.file_name, "crash-200.txt");

    // 旧报告标记不能覆盖新标记，非法文件名会被拒绝。
    mark_crash_seen(&dir, "crash-200.txt").unwrap();
    mark_crash_seen(&dir, "crash-100.txt").unwrap();
    assert_eq!(find_new_crash(&dir), None);
    assert!(mark_crash_seen(&dir, "../crash-300.txt").is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn redacts_existing_unredacted_crash_file_on_read() {
    let dir = temp_dir("redact");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("crash-55.txt"),
        "message: failed at /home/bob/saves/world-1\n",
    )
    .unwrap();
    let found = find_new_crash(&dir).unwrap();
    assert!(!found.report.contains("bob"));
    assert!(found.report.contains("<HOME>/saves/world-1"));
    let _ = fs::remove_dir_all(&dir);
}
