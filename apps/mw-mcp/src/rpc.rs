//! JSON-RPC 2.0 / MCP 消息处理与协议版本协商。通知（无 id）不应答。

use crate::content::{build_call_result, supports_structured};
use crate::launch::Manager;
use crate::tools;
use serde_json::{json, Value};

/// 支持的 MCP 协议版本（按新到旧排列）。
pub const SUPPORTED_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "\
流程一（性能分析）：先调用 mw_status 确认游戏在线，再 mw_info 读硬件与后端参数，mw_diagnose 看自动结论，必要时用 mw_hitches、mw_spans、mw_threads、mw_hotspots、mw_logs 或 mw_trace 深挖；游戏退出后可用 mw_read_report 读 last-report.json。\n\
流程二（代理整局测试）：调用 mw_launch 启动 headless（mw-agent）或 desktop（带 --agent 的 mw-game），等待探针就绪后工具清单会动态出现 mw_agent_* 工具；用 mw_agent_state 查看状态、mw_agent_act/mw_agent_wait 执行动作、mw_agent_inventory 与 mw_agent_command 核对结果、桌面端用 mw_agent_screenshot 截图（自动附带 image 内容）。多实例可用 mw_targets 与 mw_select 切换，测试结束调用 mw_stop 存档并停止。";

/// 按客户端请求版本进行协商：命中支持列表则原样返回，否则回最新版。
pub fn negotiate_version(requested: Option<&str>) -> &'static str {
    if let Some(req) = requested {
        if let Some(&matched) = SUPPORTED_VERSIONS.iter().find(|&&v| v == req) {
            return matched;
        }
    }
    SUPPORTED_VERSIONS[0]
}

/// 有状态的 MCP 服务实例，保存协商版本与当前目标管理器。
pub struct Server {
    protocol_version: String,
    /// 子进程与当前目标管理器。
    pub manager: Manager,
}

impl Default for Server {
    fn default() -> Self {
        Self::new()
    }
}

impl Server {
    /// 创建新的 MCP 服务实例。
    pub fn new() -> Self {
        Self {
            protocol_version: SUPPORTED_VERSIONS[0].to_string(),
            manager: Manager::new(),
        }
    }

    /// 处理一行 JSON-RPC 消息，返回零条、一条或多条待发送的 JSON 行（含通知）。
    pub fn handle_line(&mut self, line: &str) -> Vec<String> {
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return vec![error(Value::Null, -32700, &format!("解析失败：{e}")).to_string()]
            }
        };
        let (reply, notes) = self.handle(&msg);
        let mut out = Vec::new();
        if let Some(r) = reply {
            out.push(r.to_string());
        }
        for n in notes {
            out.push(n.to_string());
        }
        out
    }

    /// 处理一条已解析的 JSON-RPC 消息，返回 `(可选应答, 通知列表)`。
    pub fn handle(&mut self, msg: &Value) -> (Option<Value>, Vec<Value>) {
        let Some(id) = msg.get("id").cloned() else {
            return (None, Vec::new());
        };
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let mut notifications = Vec::new();
        let result = match msg["method"].as_str().unwrap_or("") {
            "initialize" => {
                let ver = negotiate_version(params["protocolVersion"].as_str());
                self.protocol_version = ver.to_string();
                json!({
                    "protocolVersion": ver,
                    "capabilities": {"tools": {"listChanged": true}},
                    "serverInfo": {"name": "mw-mcp", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": INSTRUCTIONS,
                })
            }
            "ping" => json!({}),
            "tools/list" => {
                let mut list = tools::static_list();
                for dyn_tool in self.manager.dynamic_tools() {
                    list.push(dyn_tool.schema);
                }
                json!({"tools": list})
            }
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or("");
                let outcome = tools::call_with(&mut self.manager, name, &params["arguments"]);
                if outcome.list_changed {
                    notifications.push(json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/tools/list_changed",
                    }));
                }
                let attach_png = name.starts_with("mw_agent_");
                let structured = supports_structured(&self.protocol_version);
                build_call_result(outcome.value, structured, attach_png)
            }
            other => {
                return (
                    Some(error(id, -32601, &format!("不支持的方法 {other}"))),
                    Vec::new(),
                );
            }
        };
        (
            Some(json!({"jsonrpc": "2.0", "id": id, "result": result})),
            notifications,
        )
    }
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// 兼容无状态调用的单行入口。
pub fn handle_line(line: &str) -> Option<String> {
    Server::new().handle_line(line).into_iter().next()
}

/// 兼容无状态调用的消息入口。
pub fn handle(msg: &Value) -> Option<Value> {
    Server::new().handle(msg).0
}
