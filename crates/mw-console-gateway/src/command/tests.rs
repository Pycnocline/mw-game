use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Sink {
    role: Option<Role>,
    applied: AtomicUsize,
    refuse: bool,
}

impl CommandSink for Sink {
    fn role(&self, _: u64, _: Scope) -> Option<Role> {
        self.role
    }
    fn apply(&self, _: &Envelope) -> Result<Value, Refusal> {
        if self.refuse {
            return Err(Refusal {
                reason: "no_desk".into(),
            });
        }
        let n = self.applied.fetch_add(1, Ordering::SeqCst);
        Ok(json!({"n": n}))
    }
}

fn sink(role: Option<Role>) -> Sink {
    Sink {
        role,
        applied: AtomicUsize::new(0),
        refuse: false,
    }
}

fn body(device: u32, op: u64, expect: &str, cmd: &str) -> String {
    format!(
        r#"{{"account":9,"device":{device},"op":{op},"scope":{{"team":1,"base":1}},"expect":{expect},"cmd":{cmd}}}"#
    )
}

const ORDER: &str = r#"{"type":"PlaceOrder","recipe":"gear","qty":4,"deadline_ms":null}"#;
const TARGET: &str = r#"{"type":"SetTarget","item":"gear","keep_at_least":5,"keep_at_most":null}"#;

fn run(c: &Commands, s: &Sink, who: (u64, u32), version: u64, b: &str, now: u64) -> Outcome {
    c.submit(s, who, version, b.as_bytes(), now)
}

#[test]
fn an_operator_places_an_order_once_and_a_retry_replays_the_receipt() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    let b = body(1, 7, "null", ORDER);
    let first = run(&c, &s, (9, 1), 3, &b, 1000);
    assert_eq!(first.0, "200 OK");
    assert_eq!(run(&c, &s, (9, 1), 3, &b, 2000), first);
    assert_eq!(s.applied.load(Ordering::SeqCst), 1);
}

#[test]
fn reusing_an_operation_number_for_other_content_conflicts() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    run(&c, &s, (9, 1), 3, &body(1, 7, "null", ORDER), 1000);
    let other = body(1, 7, "null", &ORDER.replace('4', "5"));
    assert_eq!(run(&c, &s, (9, 1), 3, &other, 1100).0, "409 Conflict");
}

#[test]
fn two_devices_may_use_the_same_operation_number() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    assert_eq!(
        run(&c, &s, (9, 1), 3, &body(1, 1, "null", ORDER), 0).0,
        "200 OK"
    );
    assert_eq!(
        run(&c, &s, (9, 2), 3, &body(2, 1, "null", ORDER), 0).0,
        "200 OK"
    );
    assert_eq!(s.applied.load(Ordering::SeqCst), 2);
}

#[test]
fn the_envelope_must_name_the_paired_account_and_device() {
    let (c, s) = (Commands::new(), sink(Some(Role::Manage)));
    let out = run(&c, &s, (9, 2), 3, &body(1, 1, "null", ORDER), 0);
    assert_eq!(out.0, "403 Forbidden");
    assert!(out.1.contains("wrong_device"));
    assert_eq!(s.applied.load(Ordering::SeqCst), 0);
}

#[test]
fn roles_gate_commands_and_a_hidden_base_is_refused() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    let out = run(&c, &s, (9, 1), 3, &body(1, 1, "null", TARGET), 0);
    assert!(out.1.contains("role_too_low"));
    let hidden = sink(None);
    let out = run(&c, &hidden, (9, 1), 3, &body(1, 2, "null", ORDER), 0);
    assert!(out.1.contains("no_access"));
}

#[test]
fn a_stale_expectation_reports_the_current_version() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    let out = run(&c, &s, (9, 1), 8, &body(1, 1, "7", ORDER), 0);
    assert_eq!(out.0, "409 Conflict");
    assert!(out.1.contains(r#""current":8"#));
}

#[test]
fn a_host_refusal_is_not_recorded_so_the_same_op_can_retry() {
    let c = Commands::new();
    let mut s = sink(Some(Role::Operate));
    s.refuse = true;
    let b = body(1, 1, "null", ORDER);
    let out = run(&c, &s, (9, 1), 3, &b, 0);
    assert!(out.0.starts_with("422") && out.1.contains("no_desk"));
    s.refuse = false;
    assert_eq!(run(&c, &s, (9, 1), 3, &b, 10).0, "200 OK");
}

#[test]
fn malformed_input_and_floods_are_rejected() {
    let (c, s) = (Commands::new(), sink(Some(Role::Operate)));
    assert_eq!(run(&c, &s, (9, 1), 3, "{", 0).0, "400 Bad Request");
    let unknown = body(1, 1, "null", r#"{"type":"DeleteWorld"}"#);
    assert!(run(&c, &s, (9, 1), 3, &unknown, 0)
        .1
        .contains("unknown_command"));
    let huge = body(1, 1 << 41, "null", ORDER);
    assert!(run(&c, &s, (9, 1), 3, &huge, 0).1.contains("bad_op"));
    let mut limited = 0;
    for op in 10..60 {
        if run(&c, &s, (9, 1), 3, &body(1, op, "null", ORDER), 0)
            .0
            .starts_with("429")
        {
            limited += 1;
        }
    }
    assert!(limited > 20);
}
