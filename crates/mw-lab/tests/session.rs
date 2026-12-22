//! 开关持久化与三种退回。

use mw_lab::{Experiment, Session};
use std::path::PathBuf;

const KNOWN: &[Experiment] = &[Experiment {
    id: "a",
    title: "甲",
    summary: "",
}];

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-lab-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn choice_survives_a_healthy_restart() {
    let d = dir("keep");
    let mut s = Session::start(&d, KNOWN, false).unwrap();
    assert!(!s.active("a"));
    assert!(s.set("a", true).unwrap());
    assert!(!s.set("zzz", true).unwrap());
    s.healthy().unwrap();
    let s = Session::start(&d, KNOWN, false).unwrap();
    assert!(s.active("a") && !s.tripped());
}

#[test]
fn a_run_that_never_reports_healthy_turns_everything_off() {
    let d = dir("trip");
    Session::start(&d, KNOWN, false)
        .unwrap()
        .set("a", true)
        .unwrap();
    let s = Session::start(&d, KNOWN, false).unwrap();
    assert!(s.tripped() && !s.active("a") && !s.chosen("a"));
    let s = Session::start(&d, KNOWN, false).unwrap();
    assert!(!s.tripped());
}

#[test]
fn forced_off_keeps_the_choice_and_the_marker() {
    let d = dir("off");
    Session::start(&d, KNOWN, false)
        .unwrap()
        .set("a", true)
        .unwrap();
    let s = Session::start(&d, KNOWN, true).unwrap();
    assert!(s.chosen("a") && !s.active("a") && !s.tripped());
    assert!(Session::start(&d, KNOWN, false).unwrap().tripped());
}

#[test]
fn a_failed_experiment_falls_back_for_this_run_only() {
    let d = dir("fail");
    let mut s = Session::start(&d, KNOWN, false).unwrap();
    s.set("a", true).unwrap();
    s.fail("a", "显卡不支持");
    assert!(!s.active("a"));
    assert_eq!(s.failure("a"), Some("显卡不支持"));
    s.healthy().unwrap();
    assert!(Session::start(&d, KNOWN, false).unwrap().active("a"));
}
