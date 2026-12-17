use std::io::{ErrorKind, Write};
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_mw-simulator");
const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/orders/gear-v1.json"
);

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../fixtures/orders/gear-v1.json")).unwrap()
}

fn via_stdin(input: &Value) -> Output {
    let mut child = Command::new(BIN)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bytes = serde_json::to_vec(input).unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // Drain both output pipes while writing. Invalid input may be rejected before EOF.
    let writer = thread::spawn(move || stdin.write_all(&bytes));
    let output = child.wait_with_output().unwrap();
    if let Err(err) = writer.join().unwrap() {
        assert!(!output.status.success() && err.kind() == ErrorKind::BrokenPipe);
    }
    output
}

fn assert_rejected(input: &Value, details: &[&str]) {
    let output = via_stdin(input);
    assert!(!output.status.success(), "{output:?}");
    let message = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for detail in details {
        assert!(message.contains(detail), "missing {detail:?} in {message}");
    }
}

#[test]
fn fixture_path_runs_all_three_modes() {
    let output = Command::new(BIN).arg(FIXTURE).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    for mode in ["events", "direct", "segmented"] {
        assert!(report.contains(mode), "missing {mode} in {report}");
    }
}

#[test]
fn stdin_accepts_a_different_order_and_transport_delay() {
    let mut input = fixture();
    input["order"]["units"] = json!(100);
    input["line"]["transport_ms"] = json!(17);
    input["cases"].as_array_mut().unwrap().truncate(1);
    let expected = &mut input["cases"][0]["expected"];
    // A single batch needs 10 s of pressing, 17 ms in transit and 12 s of assembly.
    expected["completed_at_ms"] = json!(22_017);
    let checkpoints = expected["checkpoints"].as_array_mut().unwrap();
    let mut finished = checkpoints.pop().unwrap();
    finished["at_ms"] = json!(22_017);
    finished["eta_ms"] = json!(22_017);
    finished["pressed"] = json!(100);
    finished["delivered"] = json!(100);
    checkpoints.truncate(1);
    checkpoints[0]["eta_ms"] = json!(22_017);
    checkpoints.push(finished);
    let output = via_stdin(&input);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn reports_the_first_incorrect_checkpoint_even_when_delivery_is_correct() {
    let mut input = fixture();
    let checkpoints = &mut input["cases"][0]["expected"]["checkpoints"];
    checkpoints[3]["eta_ms"] = json!(1_225_001);
    checkpoints[4]["press_powered"] = json!(false);
    assert_rejected(
        &input,
        &[
            "continuous",
            "37000",
            "eta_ms",
            "expected",
            "1225001",
            "actual",
            "1225000",
        ],
    );
}

#[test]
fn nullable_checkpoint_fields_must_be_present() {
    for field in ["eta_ms", "blocked_reason"] {
        let mut input = fixture();
        let first = &mut input["cases"][0]["expected"]["checkpoints"][0];
        first.as_object_mut().unwrap().remove(field).unwrap();
        assert_rejected(&input, &[field]);
    }
}

#[test]
fn rejects_zero_transport_delay() {
    let mut input = fixture();
    input["line"]["transport_ms"] = json!(0);
    assert_rejected(&input, &["transport_ms"]);
}

#[test]
fn rejects_duplicate_or_zero_sequence_numbers() {
    for seq in [1, 0] {
        let mut input = fixture();
        let commands = &mut input["cases"][1]["commands"];
        commands[0]["seq"] = json!(1);
        commands[1]["seq"] = json!(seq);
        assert_rejected(&input, &["seq"]);
    }
}

#[test]
fn query_in_a_pause_does_not_reveal_the_future_restart() {
    let output = Command::new(BIN)
        .args(["--at", "pause_mid_batch", "305000"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let snapshot: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(snapshot["press_progress_ms"], 5000);
    assert_eq!(snapshot["pressing"], 100);
    assert_eq!(snapshot["blocked_reason"], "press_power_off");
    assert_eq!(snapshot.get("eta_ms"), Some(&Value::Null));
}

#[test]
fn validates_the_actual_finish_even_when_checkpoints_end_early() {
    let mut input = fixture();
    let expected = &mut input["cases"][0]["expected"];
    expected["checkpoints"].as_array_mut().unwrap().truncate(1);
    expected["completed_at_ms"] = json!(1_226_000);
    assert_rejected(
        &input,
        &["continuous", "completed_at_ms", "1226000", "1225000"],
    );
}

#[test]
fn missing_restore_stops_after_the_last_known_event() {
    let mut input = fixture();
    let cases = input["cases"].as_array_mut().unwrap();
    cases.retain(|c| c["name"] == "pause_mid_batch");
    cases[0]["commands"].as_array_mut().unwrap().truncate(1);
    cases[0]["expected"]["checkpoints"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    assert_rejected(&input, &["blocked", "press_power_off"]);
}

#[test]
fn diagnoses_differences_in_specification_order() {
    let mut input = fixture();
    let point = &mut input["cases"][0]["expected"]["checkpoints"][0];
    point["waiting"] = json!(100);
    point["assembling"] = json!(100);
    assert_rejected(&input, &["at_ms=0 events waiting: expected 100, actual 0"]);
}

#[test]
fn rejects_a_command_outside_the_clock_range_before_replay() {
    let mut input = fixture();
    input["cases"][0]["commands"] = json!([
        {"at_ms": u64::MAX, "seq": 1, "kind": "press_on"}
    ]);
    assert_rejected(&input, &["continuous", "simulation time exceeds"]);
}

#[test]
fn slower_press_is_the_bottleneck_through_a_power_interruption() {
    let output = Command::new(BIN)
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/orders/slow-press-v1.json"
        ))
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("PASS slow_continuous  completed_at_ms=88"));
    assert!(report.contains("PASS slow_pause  completed_at_ms=103"));
}
