//! MCP 协议升级、动态代理工具、PNG 转 image 及可执行文件查找顺序测试。

use mw_mcp::content::base64_encode;
use mw_mcp::process::resolve_binary;
use mw_mcp::rpc::{negotiate_version, Server};
use mw_telemetry::probe::Probe;
use mw_telemetry::{Extension, Telemetry};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct FakeAgent {
    png_path: PathBuf,
    seen: Arc<Mutex<Vec<Value>>>,
}

impl Extension for FakeAgent {
    fn tools(&self) -> Value {
        json!([
            {
                "name": "agent.state",
                "title": "读取状态",
                "description": "返回玩家与世界状态",
                "inputSchema": {"type": "object", "properties": {}},
                "readOnly": true
            },
            {
                "name": "agent.screenshot",
                "title": "截图",
                "description": "保存 PNG 截图",
                "inputSchema": {"type": "object", "properties": {}},
                "readOnly": false,
                "timeout_ms": 15000
            }
        ])
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        self.seen.lock().unwrap().push(req.clone());
        match req.get("cmd").and_then(Value::as_str)? {
            "agent.state" => Some(json!({"ok": true, "mode": "survival"})),
            "agent.screenshot" => Some(json!({
                "ok": true,
                "path": self.png_path,
                "width": 1,
                "height": 1,
            })),
            _ => None,
        }
    }
}

#[test]
fn version_negotiation_and_annotations() {
    assert_eq!(negotiate_version(Some("2025-06-18")), "2025-06-18");
    assert_eq!(negotiate_version(Some("2025-03-26")), "2025-03-26");
    assert_eq!(negotiate_version(Some("2024-11-05")), "2024-11-05");
    assert_eq!(negotiate_version(Some("2099-01-01")), "2025-06-18");
    assert_eq!(negotiate_version(None), "2025-06-18");

    let mut server = Server::new();
    let (init, notes) = server.handle(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18"}
    }));
    assert!(notes.is_empty());
    let init = init.unwrap();
    assert_eq!(init["result"]["capabilities"]["tools"]["listChanged"], true);

    let (listed, _) = server.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let tools = listed.unwrap()["result"]["tools"]
        .as_array()
        .unwrap()
        .clone();
    assert!(tools.iter().any(|t| t["name"] == "mw_trace"));
    let threads = tools.iter().find(|t| t["name"] == "mw_threads").unwrap();
    let desc = threads["description"].as_str().unwrap();
    assert!(desc.contains("Windows") && desc.contains("macOS"));
    for t in &tools {
        assert!(t["title"].as_str().is_some_and(|s| !s.is_empty()), "{t}");
        let ann = &t["annotations"];
        assert!(ann["readOnlyHint"].is_boolean(), "{t}");
        assert!(ann["destructiveHint"].is_boolean(), "{t}");
        assert!(ann["idempotentHint"].is_boolean(), "{t}");
        assert_eq!(ann["openWorldHint"], false, "{t}");
    }
}

#[test]
fn base64_rfc4648_vectors() {
    let cases = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (raw, expected) in cases {
        assert_eq!(base64_encode(raw.as_bytes()), expected);
    }
}

#[test]
fn dynamic_tools_forwarding_structured_content_and_png_image() {
    let dir = std::env::temp_dir().join(format!("mw-mcp-dyn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let png_bytes = b"\x89PNG\r\n\x1a\nfake";
    let png_path = dir.join("shot.png");
    std::fs::write(&png_path, png_bytes).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let ext = Arc::new(FakeAgent {
        png_path: png_path.clone(),
        seen: seen.clone(),
    });
    let _probe =
        Probe::start_with(Telemetry::new(8, 8), 0, &dir, Some(ext), "desktop", true).unwrap();

    let mut server = Server::new();
    server.handle(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18"}
    }));
    let (sel, notes) = server.handle(&json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "mw_select", "arguments": {"dir": dir}}
    }));
    assert_eq!(sel.unwrap()["result"]["isError"], false);
    assert_eq!(notes[0]["method"], "notifications/tools/list_changed");

    let (listed, _) = server.handle(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}));
    let tools = listed.unwrap()["result"]["tools"]
        .as_array()
        .unwrap()
        .clone();
    let state_tool = tools
        .iter()
        .find(|t| t["name"] == "mw_agent_state")
        .unwrap();
    assert_eq!(state_tool["annotations"]["readOnlyHint"], true);

    let (shot, _) = server.handle(&json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": {"name": "mw_agent_screenshot", "arguments": {}}
    }));
    let res = &shot.unwrap()["result"];
    assert_eq!(res["isError"], false);
    assert_eq!(res["structuredContent"]["width"], 1);
    let img = &res["content"][1];
    assert_eq!(img["type"], "image");
    assert_eq!(img["mimeType"], "image/png");
    assert_eq!(img["data"], base64_encode(png_bytes));
    {
        let recorded = seen.lock().unwrap();
        let last = recorded.last().unwrap();
        assert_eq!(last["cmd"], "agent.screenshot");
        assert_eq!(last["timeout_ms"], 15000);
    }

    // 旧版协议（2025-03-26）不应带 structuredContent。
    server.handle(&json!({
        "jsonrpc": "2.0", "id": 5, "method": "initialize",
        "params": {"protocolVersion": "2025-03-26"}
    }));
    let (state, _) = server.handle(&json!({
        "jsonrpc": "2.0", "id": 6, "method": "tools/call",
        "params": {"name": "mw_agent_state", "arguments": {}}
    }));
    let state_res = &state.unwrap()["result"];
    assert_eq!(state_res["isError"], false);
    assert!(state_res.get("structuredContent").is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn resolve_binary_follows_priority_order() {
    let root = std::env::temp_dir().join(format!("mw-mcp-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let env_bin = root.join("override/mw-agent");
    let exe_dir = root.join("sibling");
    let rel_dir = root.join("client/target/release");
    let dbg_dir = root.join("client/target/debug");
    for d in [env_bin.parent().unwrap(), &exe_dir, &rel_dir, &dbg_dir] {
        std::fs::create_dir_all(d).unwrap();
    }
    let touch = |p: &PathBuf| {
        std::fs::write(p, b"").unwrap();
    };
    let dbg = dbg_dir.join("mw-agent");
    let rel = rel_dir.join("mw-agent");
    let sib = exe_dir.join("mw-agent");

    assert_eq!(
        resolve_binary("headless", None, Some(&exe_dir), &root, ""),
        None
    );
    touch(&dbg);
    assert_eq!(
        resolve_binary("headless", None, Some(&exe_dir), &root, ""),
        Some(dbg.clone())
    );
    touch(&rel);
    assert_eq!(
        resolve_binary("headless", None, Some(&exe_dir), &root, ""),
        Some(rel.clone())
    );
    touch(&sib);
    assert_eq!(
        resolve_binary("headless", None, Some(&exe_dir), &root, ""),
        Some(sib.clone())
    );
    touch(&env_bin);
    assert_eq!(
        resolve_binary("headless", Some(&env_bin), Some(&exe_dir), &root, ""),
        Some(env_bin.clone())
    );
    let _ = std::fs::remove_dir_all(&root);
}
