use mw_mcp::rpc::handle_line;
use mw_telemetry::{probe::Probe, Telemetry};
use serde_json::{json, Value};

fn rpc(v: Value) -> Value {
    serde_json::from_str(&handle_line(&v.to_string()).unwrap()).unwrap()
}

#[test]
fn protocol_basics() {
    let r = rpc(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
    );
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    let l = rpc(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}));
    assert!(l["result"]["tools"].as_array().unwrap().len() >= 10);
    assert_eq!(
        rpc(json!({"jsonrpc":"2.0","id":3,"method":"nope"}))["error"]["code"],
        -32601
    );
    assert_eq!(
        serde_json::from_str::<Value>(&handle_line("{").unwrap()).unwrap()["error"]["code"],
        -32700
    );
}

// 环境变量是进程级的，把依赖它的断言放在同一个测试里。
#[test]
fn tools_reach_probe_and_report_file() {
    let dir = std::env::temp_dir().join(format!("mw-mcp-test-{}", std::process::id()));
    std::env::set_var("MW_PROBE_DIR", &dir);
    let off = rpc(
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"mw_status","arguments":{}}}),
    );
    assert_eq!(off["result"]["isError"], true);
    let hub = Telemetry::new(128, 16);
    for _ in 0..40 {
        hub.frame();
        hub.add_span("draw", 1000);
    }
    hub.log(mw_telemetry::Level::Warn, "gpu", "显存紧张");
    let _probe = Probe::start(hub.clone(), 0, &dir).unwrap();
    let call = |name: &str, args: Value| {
        rpc(
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}),
        )
    };
    let s = call("mw_frame_stats", json!({"last": 20}));
    assert_eq!(s["result"]["isError"], false);
    assert!(s["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"frames\": 20"));
    let l = call("mw_logs", json!({"level": "warn"}));
    assert!(l["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("显存紧张"));
    let path = dir.join("report.json");
    mw_telemetry::probe::write_report(&hub, &path).unwrap();
    let r = call("mw_read_report", json!({"path": path.to_str().unwrap()}));
    assert_eq!(r["result"]["isError"], false);
    let _ = std::fs::remove_dir_all(dir);
}
