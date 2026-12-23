//! 探针扩展接口、邮箱与 `client::ask_at` 的集成测试。

use mw_telemetry::probe::Probe;
use mw_telemetry::{client, Extension, Mailbox, Telemetry};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

struct FakeExt {
    box_: Mailbox,
}

impl Extension for FakeExt {
    fn tools(&self) -> Value {
        json!([
            {
                "name": "agent.echo",
                "title": "回显",
                "description": "原样返回参数",
                "inputSchema": {"type": "object", "properties": {"msg": {"type": "string"}}},
                "readOnly": true
            },
            {
                "name": "agent.slow",
                "title": "慢命令",
                "description": "等待超时",
                "inputSchema": {"type": "object"},
                "readOnly": false
            }
        ])
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        if matches!(cmd, "agent.echo" | "agent.slow") {
            let timeout = req
                .get("timeout_ms")
                .and_then(Value::as_u64)
                .map_or(Duration::from_secs(2), Duration::from_millis);
            Some(self.box_.ask(req.clone(), timeout))
        } else {
            None
        }
    }
}

#[test]
fn mailbox_cross_thread_and_timeout() {
    let mb = Mailbox::new();
    let mb2 = mb.clone();
    let worker = std::thread::spawn(move || {
        mb2.ask(json!({"cmd": "agent.echo", "v": 7}), Duration::from_secs(2))
    });
    while mb.pending() == 0 {
        std::thread::sleep(Duration::from_millis(5));
    }
    mb.drain(|req| json!({"ok": true, "echo": req["v"]}));
    assert_eq!(mb.pending(), 0);
    assert_eq!(worker.join().unwrap(), json!({"ok": true, "echo": 7}));

    // 超时后返回中文错误，且 drain 不会再执行过期请求。
    let timed_out = mb.ask(json!({"cmd": "agent.slow"}), Duration::from_millis(60));
    assert_eq!(timed_out["ok"], false);
    assert!(timed_out["error"]
        .as_str()
        .unwrap()
        .contains("游戏主循环在"));
    let mut called = false;
    mb.drain(|_| {
        called = true;
        json!({"ok": true})
    });
    assert!(!called);
}

#[test]
fn probe_extension_tcp_roundtrip_and_unknown_commands() {
    let dir = std::env::temp_dir().join(format!("mw-probe-ext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let hub = Telemetry::new(16, 16);
    let mb = Mailbox::new();
    let ext = Arc::new(FakeExt { box_: mb.clone() });
    let _probe = Probe::start_with(hub, 0, &dir, Some(ext), "headless", true).unwrap();

    // 核对 endpoint.json 新增字段。
    let ep = client::discover_at(&dir).unwrap();
    assert_eq!(ep.kind.as_deref(), Some("headless"));
    assert_eq!(ep.pid, Some(std::process::id()));
    assert!(ep.control);
    let ep_file = client::discover_at(&dir.join("endpoint.json")).unwrap();
    assert_eq!(ep_file.addr, ep.addr);

    // 内置 tools 命令。
    let tools = client::ask_at(&dir, json!({"cmd": "tools"}), Duration::from_secs(2)).unwrap();
    assert_eq!(tools["ok"], true);
    assert_eq!(tools["tools"].as_array().unwrap().len(), 2);

    // 经 TCP 往返执行扩展命令。
    let dir_clone = dir.clone();
    let caller = std::thread::spawn(move || {
        client::ask_at(
            &dir_clone,
            json!({"cmd": "agent.echo", "msg": "你好"}),
            Duration::from_secs(2),
        )
        .unwrap()
    });
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while mb.pending() == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    mb.drain(|req| json!({"ok": true, "msg": req["msg"]}));
    let reply = caller.join().unwrap();
    assert_eq!(reply, json!({"ok": true, "msg": "你好"}));

    // 请求带 timeout_ms 时，超时返回中文错误。
    let slow = client::ask_at(
        &dir,
        json!({"cmd": "agent.slow", "timeout_ms": 80}),
        Duration::from_secs(2),
    )
    .unwrap();
    assert_eq!(slow["ok"], false);
    assert!(slow["error"].as_str().unwrap().contains("没有处理这条命令"));

    // 未知命令列表同时包含内置命令与扩展命令。
    let unknown = client::ask_at(&dir, json!({"cmd": "nope"}), Duration::from_secs(2)).unwrap();
    assert_eq!(unknown["ok"], false);
    let cmds = unknown["commands"].as_array().unwrap();
    assert!(cmds.iter().any(|c| c == "tools"));
    assert!(cmds.iter().any(|c| c == "agent.echo"));
    assert!(cmds.iter().any(|c| c == "agent.slow"));

    // 无扩展时 tools 返回空数组。
    let dir2 = std::env::temp_dir().join(format!("mw-probe-ro-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir2);
    let _ro = Probe::start(Telemetry::new(8, 8), 0, &dir2).unwrap();
    let ep2 = client::discover_at(&dir2).unwrap();
    assert!(!ep2.control);
    let empty = client::ask_at(&dir2, json!({"cmd": "tools"}), Duration::from_secs(2)).unwrap();
    assert_eq!(empty, json!({"ok": true, "tools": []}));

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
