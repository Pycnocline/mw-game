use serde_json::Value;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_mw-simulator");
const SLOW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/orders/slow-press-v1.json"
);

#[test]
fn short_outage_matrix_has_one_json_report_and_a_baseline_for_each_rate() {
    // 13 lines checks uneven partitions. Stop after the off-grid outage
    // but before the last completion. Preflight still checks all 11 points.
    let output = Command::new(BIN)
        .args([SLOW, "--bench", "--duration-ms", "101", "--lines", "13"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["duration_ms"], 101);
    assert_eq!(report["lines"], 13);
    assert_eq!(report["coordination"], "lockstep_caller_participates");
    assert_eq!(report["preflight_checkpoints"], 11);
    assert_eq!(report["round_robin_cases"][1], "slow_pause");
    let rows = report["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    for (group, tps) in rows.chunks_exact(4).zip([20_u64, 60, 120]) {
        let base = group[0]["total_ns"].as_u64().unwrap();
        for (row, workers) in group.iter().zip([1, 2, 4, 8]) {
            assert_eq!(row["tps"], tps);
            assert_eq!(row["workers"], workers);
            assert_eq!(row["steps"], (101 * tps).div_ceil(1000));
            let total = row["total_ns"].as_u64().unwrap();
            assert!(row["p99_step_ns"].as_u64().unwrap() <= total);
            assert!(
                row["peak_backlog_ns"].as_u64().unwrap() >= row["end_backlog_ns"].as_u64().unwrap()
            );
            if total > 0 {
                let ratio = row["speedup_vs_1"].as_f64().unwrap();
                assert!((ratio * total as f64 - base as f64).abs() < 0.01);
            }
        }
    }
}

#[test]
fn benchmark_requires_explicit_input_and_bounded_options() {
    for args in [
        vec!["--bench"],
        vec![SLOW, "--bench", "--lines", "7"],
        vec![SLOW, "--bench", "--duration-ms", "0"],
        vec![SLOW, "--bench", "--duration-ms", "18446744073709551615"],
        vec![SLOW, "--bench", "--lines", "20", "--lines", "100"],
    ] {
        let output = Command::new(BIN).args(args).output().unwrap();
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "{output:?}"
        );
    }
}

#[test]
fn dense_pressure_fixture_exercises_hundreds_of_batches() {
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/orders/dense-press-v1.json"
    );
    let output = Command::new(BIN).args([fixture]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("completed_at_ms=12488  checkpoints=13"));
}
