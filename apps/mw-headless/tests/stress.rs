//! 时间加速压测开关：仅 `stress` 特性可用，加速不改变确定性。

#[cfg(feature = "stress")]
use std::path::PathBuf;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mw-headless"))
        .args(args)
        .output()
        .unwrap()
}

#[cfg(feature = "stress")]
fn log() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/runtime/power-basic.cmd")
        .to_str()
        .unwrap()
        .to_string()
}

#[cfg(not(feature = "stress"))]
#[test]
fn time_scale_is_rejected_without_the_feature() {
    let out = run(&["--steps", "2", "--time-scale", "2"]);
    assert!(!out.status.success());
    let help = String::from_utf8(run(&["--help"]).stdout).unwrap();
    assert!(!help.contains("time-scale"));
}

#[cfg(feature = "stress")]
fn digest(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().last().unwrap().to_string()
}

#[cfg(feature = "stress")]
#[test]
fn time_scale_matches_the_same_total_steps_for_any_thread_count() {
    let log = log();
    let plain = run(&["--steps", "600", "--log", &log]);
    for threads in ["1", "4"] {
        let fast = run(&[
            "--steps",
            "100",
            "--time-scale",
            "6",
            "--threads",
            threads,
            "--log",
            &log,
        ]);
        assert_eq!(digest(&fast), digest(&plain));
    }
}

#[cfg(feature = "stress")]
#[test]
fn time_scale_prints_throughput_and_system_timings() {
    let out = run(&["--steps", "20", "--time-scale", "5", "--modules", "all"]);
    assert!(out.status.success());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("stress time_scale=5 ticks=100 "));
    assert!(err.contains("machine_steps_per_s="));
    assert!(err.contains("stress system="));
}

#[cfg(feature = "stress")]
#[test]
fn time_scale_zero_is_rejected() {
    assert!(!run(&["--time-scale", "0"]).status.success());
}
