//! JSON-RPC 2.0 / MCP 消息处理。通知（无 id）不应答。

use crate::tools;
use serde_json::{json, Value};

pub fn handle_line(line: &str) -> Option<String> {
    let msg: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(error(Value::Null, -32700, &format!("解析失败：{e}")).to_string()),
    };
    handle(&msg).map(|v| v.to_string())
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match msg["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2024-11-05"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "mw-mcp", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "先 mw_status 确认游戏在线，再 mw_info 读硬件参数，mw_diagnose 看结论，必要时用 mw_hitches、mw_spans、mw_logs 深挖。"
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools::list()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let (text, bad) = match tools::call(name, &params["arguments"]) {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": bad})
        }
        other => return Some(error(id, -32601, &format!("不支持的方法 {other}"))),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}
