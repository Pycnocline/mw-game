//! 无窗口运行器回归测试：日志回放确定性、分配器切换与存档保留（验收 12）。

use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mw-headless")
}

fn run_cli(args: &[&str]) -> String {
    let out = Command::new(bin()).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "命令失败: {}\nstderr: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn headless_replay_is_deterministic_and_supports_save_load() {
    let log = repo_root().join("fixtures/runtime/power-basic.cmd");
    let log_str = log.to_str().unwrap();

    let args = [
        "--seed",
        "1",
        "--steps",
        "2000",
        "--threads",
        "4",
        "--log",
        log_str,
    ];
    let out1 = run_cli(&args);
    let out2 = run_cli(&args);
    assert_eq!(out1, out2);

    let last = out1.lines().last().unwrap();
    assert!(last.starts_with("digest="));
    assert_eq!(last.len(), "digest=".len() + 16);

    let opt = run_cli(&[
        "--seed",
        "1",
        "--steps",
        "2000",
        "--threads",
        "4",
        "--allocator",
        "opt",
        "--log",
        log_str,
    ]);
    assert!(opt.lines().last().unwrap().starts_with("digest="));

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let save_dir = std::env::temp_dir().join(format!("mw-hl-{}-{nanos}", std::process::id()));
    let save_str = save_dir.to_str().unwrap();

    let split1 = run_cli(&[
        "--seed", "1", "--steps", "1000", "--save", save_str, "--log", log_str,
    ]);
    let split2 = run_cli(&[
        "--load", save_str, "--save", save_str, "--steps", "1000", "--log", log_str,
    ]);
    assert_eq!(split1.lines().last().unwrap().len(), 23);
    assert_eq!(split2.lines().last().unwrap(), last);

    let disabled = run_cli(&[
        "--load",
        save_str,
        "--disable",
        "base:power",
        "--steps",
        "10",
    ]);
    assert!(disabled.lines().any(|l| l == "kept=base:power"));
    let _ = std::fs::remove_dir_all(save_dir);
}
