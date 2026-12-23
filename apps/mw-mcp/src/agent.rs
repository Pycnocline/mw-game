//! 代理动态工具映射与命令转发。
//!
//! 从在线探针的内置 `tools` 命令拉取宿主登记的 `agent.*` 工具，映射为
//! `mw_agent_*` MCP 工具，并将调用转发回宿主探针。

use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// 代理命令默认超时时间（毫秒）。
pub const DEFAULT_AGENT_TIMEOUT_MS: u64 = 60_000;

/// 缓存的一条动态代理工具。
#[derive(Clone, Debug)]
pub struct AgentTool {
    /// MCP 对外工具名（如 `mw_agent_state`）。
    pub mcp_name: String,
    /// 宿主探针命令名（如 `agent.state`）。
    pub host_name: String,
    /// 宿主建议的超时时间（毫秒）。
    pub timeout_ms: u64,
    /// 完整的 MCP Tool JSON 描述。
    pub schema: Value,
}

/// 把宿主工具名（如 `agent.state`）映射为 MCP 工具名（`mw_agent_state`）。
pub fn host_to_mcp_name(host_name: &str) -> String {
    format!("mw_{}", host_name.replace('.', "_"))
}

/// 把宿主 `tools` 数组中的单个条目映射为 [`AgentTool`]。
pub fn map_host_tool(raw: &Value) -> Option<AgentTool> {
    let host_name = raw.get("name").and_then(Value::as_str)?;
    if host_name.is_empty() {
        return None;
    }
    let mcp_name = host_to_mcp_name(host_name);
    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or(host_name);
    let description = raw.get("description").and_then(Value::as_str).unwrap_or("");
    let input_schema = raw
        .get("inputSchema")
        .cloned()
        .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
    let read_only = raw
        .get("readOnly")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let timeout_ms = raw
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .filter(|&ms| ms > 0)
        .unwrap_or(DEFAULT_AGENT_TIMEOUT_MS);
    let schema = json!({
        "name": mcp_name,
        "title": title,
        "description": description,
        "inputSchema": input_schema,
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": !read_only,
            "idempotentHint": read_only,
            "openWorldHint": false,
        }
    });
    Some(AgentTool {
        mcp_name,
        host_name: host_name.to_string(),
        timeout_ms,
        schema,
    })
}

/// 向指定探针目录拉取宿主登记的动态工具清单。
pub fn fetch_host_tools(target_dir: &Path) -> Result<Vec<AgentTool>, String> {
    let reply = client::ask_at(target_dir, json!({"cmd": "tools"}), Duration::from_secs(5))?;
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("读取工具清单失败").into());
    }
    let list = reply
        .get("tools")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    Ok(list.iter().filter_map(map_host_tool).collect())
}

/// 将动态工具调用转发给目标探针。
pub fn call_host_tool(
    target_dir: &Path,
    host_cmd: &str,
    args: &Value,
    timeout_ms: u64,
) -> Result<Value, String> {
    let mut req = args.as_object().cloned().unwrap_or_default();
    req.insert("cmd".into(), json!(host_cmd));
    let effective_ms = req
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .filter(|&ms| ms > 0)
        .unwrap_or(timeout_ms);
    req.entry("timeout_ms")
        .or_insert_with(|| json!(effective_ms));
    let reply = client::ask_at(
        target_dir,
        Value::Object(req),
        Duration::from_millis(effective_ms.saturating_add(5_000)),
    )?;
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("代理命令执行失败").into());
    }
    Ok(reply)
}

/// 在未命中缓存时，把 `mw_agent_*` 名称兜底还原成 `agent.*`。
pub fn fallback_host_name(mcp_name: &str) -> Option<String> {
    mcp_name
        .strip_prefix("mw_agent_")
        .filter(|rest| !rest.is_empty())
        .map(|rest| format!("agent.{rest}"))
}
