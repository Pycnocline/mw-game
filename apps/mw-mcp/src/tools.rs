//! 静态工具清单与工具调用路由。

use crate::agent;
use crate::launch::Manager;
use mw_telemetry::client;
use serde_json::{json, Value};
use std::time::Duration;

fn int(desc: &str) -> Value {
    json!({"type": "integer", "description": desc})
}

fn tool(
    name: &str,
    title: &str,
    desc: &str,
    props: Value,
    read_only: bool,
    destructive: bool,
    idempotent: bool,
) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props},
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "idempotentHint": idempotent,
            "openWorldHint": false,
        }
    })
}

/// 返回全部静态 MCP 工具（遥测查询与生命周期管理）。
pub fn static_list() -> Vec<Value> {
    let last = || json!({"last": int("只看最近多少帧，默认 600；0 表示全部保留的帧")});
    vec![
        tool("mw_status", "探针状态", "游戏探针是否可连接，以及运行时长。", json!({}), true, false, true),
        tool("mw_info", "环境信息", "CPU、GPU、内存、系统、驱动、后端、构建与窗口参数，以及进程内存和线程数。调试前先读它。", json!({}), true, false, true),
        tool("mw_frame_stats", "帧时间统计", "帧率与帧时间统计：平均、1% 低帧、p50/p95/p99、最大值、标准差。", last(), true, false, true),
        tool("mw_frames", "逐帧记录", "逐帧记录（帧号、时间、帧时间、各分段耗时），最多 2000 帧。", last(), true, false, true),
        tool("mw_spans", "分段耗时", "各分段（网格生成、绘制、模拟等）的平均耗时、占比和最大值。", last(), true, false, true),
        tool("mw_hitches", "卡顿帧", "卡顿帧列表，含最慢分段和未归属的耗时。",
            json!({"last": int("最近多少帧"), "threshold_ms": {"type": "number", "description": "阈值毫秒；默认中位数三倍且不低于 20"}}), true, false, true),
        tool("mw_threads", "线程 CPU", "逐线程 CPU 占用（每秒刷新）：区分瓶颈在主线程、流式加载还是网格线程。支持 Linux、Windows、macOS。", json!({}), true, false, true),
        tool("mw_counters", "计数器与量表", "游戏登记的计数器和量表（区块数、实体数、上传字节、显存等）。", json!({}), true, false, true),
        tool("mw_logs", "游戏日志", "拉取游戏日志。用 since 传上次最大序号做增量。", json!({
            "since": int("只要序号大于它的日志"),
            "level": {"type": "string", "enum": ["trace","debug","info","warn","error"]},
            "contains": {"type": "string", "description": "消息或模块名包含的文字"},
            "limit": int("最多条数，默认 200")
        }), true, false, true),
        tool("mw_hotspots", "tick 热点", "tick 热点：按系统、64 格区域、单台机器（系统 id+坐标）排名的每拍耗时与工作量 Top-N。服务端默认不开检测，先传 enable=true，跑一阵再读。区域与机器级按 sample_every 拍抽样。",
            json!({
                "top": int("每类取前多少名，默认 10"),
                "enable": {"type": "boolean", "description": "开启或关闭检测"},
                "sample_every": int("区域与机器级抽样间隔（拍），默认 16，1 为每拍"),
                "reset": {"type": "boolean", "description": "先清空累计数据再读"}
            }), false, false, true),
        tool("mw_diagnose", "自动诊断", "自动诊断：整体帧率、卡顿、不稳定、最耗时分段、未埋点时间。先看它再深挖。", last(), true, false, true),
        tool("mw_report", "完整报告", "一次取回完整报告（系统、统计、分段、卡顿、计数器、诊断、日志）。", json!({}), true, false, true),
        tool("mw_trace", "保存时间线录制", "让游戏把内存里最近几秒的时间线存成 .mwtrace 文件并返回路径。", json!({}), false, false, false),
        tool("mw_read_report", "读取报告文件", "读取游戏退出时写出的报告文件，用于游戏已关闭后的分析。",
            json!({"path": {"type": "string", "description": "报告文件路径"}}), true, false, true),
        tool("mw_launch", "启动代理目标", "启动无头代理宿主（mw-agent）、带 --agent 的桌面客户端，或独立服务端（mw-network）。",
            json!({
                "target": {"type": "string", "enum": ["headless", "desktop", "server"], "description": "要启动的目标类型"},
                "seed": int("世界种子（仅无头）"),
                "trial": {"type": "string", "description": "试玩场景编号（仅无头）"},
                "creative": {"type": "boolean", "description": "是否以创造模式启动（仅无头）"},
                "flat": {"type": "boolean", "description": "新建世界时使用超平坦预设（仅无头）"},
                "world": {"type": "string", "description": "存档目录路径（无头或服务端）"},
                "save_dir": {"type": "string", "description": "桌面端存档目录（MW_SAVE_DIR）"},
                "tier": {"type": "string", "enum": ["baseline", "low", "high", "top"], "description": "桌面端开局光影档位"},
                "compat": {"type": "boolean", "description": "桌面端兼容渲染模式"},
                "metal": {"type": "boolean", "description": "桌面端 Metal 后端"},
                "port": int("服务端监听端口（默认自动分配本机空闲端口）"),
                "invite": {"type": "string", "description": "服务端邀请码"},
                "admin": {"type": "string", "description": "服务端管理员账号"},
                "view": int("服务端视距半径（区块）"),
                "env": {"type": "object", "description": "附加环境变量键值"},
                "args": {"type": "array", "items": {"type": "string"}, "description": "附加启动参数"}
            }), false, false, false),
        tool("mw_batch", "批量执行工具", "在一次调用内顺序执行最多 64 步 MCP 工具（禁止嵌套 mw_batch）。",
            json!({
                "steps": {"type": "array", "items": {"type": "object"}, "description": "步骤列表 [{tool, args?}]"},
                "stop_on_error": {"type": "boolean", "description": "遇错是否立即停止，默认 true"}
            }), false, false, false),
        tool("mw_targets", "目标列表", "列出由 mw-mcp 拉起的代理进程以及默认探针目录里发现的在线实例。", json!({}), true, false, true),
        tool("mw_select", "切换目标", "将后续工具调用切换到指定探针目录。",
            json!({"dir": {"type": "string", "description": "探针发现目录或 endpoint.json 路径"}}), false, false, true),
        tool("mw_stop", "停止目标", "先发送 agent.quit 请求存档退出，等待片刻后仍未结束再强制停止。",
            json!({"target": {"type": "string", "description": "目标目录路径或类型（headless/desktop）；省略则停止当前目标"}}), false, true, true),
    ]
}

/// 兼容旧调用的静态工具清单。
pub fn list() -> Vec<Value> {
    static_list()
}

const FORWARD: [(&str, &str); 13] = [
    ("mw_status", "ping"),
    ("mw_info", "info"),
    ("mw_frame_stats", "stats"),
    ("mw_frames", "frames"),
    ("mw_spans", "spans"),
    ("mw_hitches", "hitches"),
    ("mw_counters", "counters"),
    ("mw_threads", "threads"),
    ("mw_logs", "logs"),
    ("mw_hotspots", "hotspots"),
    ("mw_diagnose", "diagnose"),
    ("mw_report", "report"),
    ("mw_trace", "trace"),
];

/// 工具调用结果：包含 JSON 值以及是否触发了目标切换（需发送 `list_changed`）。
pub struct CallOutcome {
    /// 成功时的 JSON 对象，失败时为中文错误信息。
    pub value: Result<Value, String>,
    /// 本次调用是否改变了当前目标或工具清单。
    pub list_changed: bool,
}

/// 通过管理器分发一次工具调用。
pub fn call_with(manager: &mut Manager, name: &str, args: &Value) -> CallOutcome {
    match name {
        "mw_launch" => {
            let value = manager.launch(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_batch" => crate::batch::run(manager, args),
        "mw_targets" => CallOutcome {
            value: Ok(manager.list_targets()),
            list_changed: false,
        },
        "mw_select" => {
            let value = manager.select(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_stop" => {
            let value = manager.stop(args);
            let list_changed = value.is_ok();
            CallOutcome {
                value,
                list_changed,
            }
        }
        "mw_read_report" => CallOutcome {
            value: read_report(args),
            list_changed: false,
        },
        _ => {
            let value = if let Some((_, cmd)) = FORWARD.iter().find(|(n, _)| *n == name) {
                call_probe(manager, cmd, args)
            } else {
                call_dynamic(manager, name, args)
            };
            CallOutcome {
                value,
                list_changed: false,
            }
        }
    }
}

/// 兼容旧接口：无管理器上下文地执行一次静态工具调用。
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let mut manager = Manager::new();
    call_with(&mut manager, name, args)
        .value
        .map(|v| serde_json::to_string_pretty(&v).unwrap_or_default())
}

fn read_report(args: &Value) -> Result<Value, String> {
    let path = args["path"].as_str().ok_or("缺少 path")?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("读不了 {path}：{e}"))?;
    serde_json::from_str::<Value>(&text).map_err(|e| format!("报告不是合法 JSON：{e}"))
}

fn call_probe(manager: &Manager, cmd: &str, args: &Value) -> Result<Value, String> {
    let mut req = args.as_object().cloned().unwrap_or_default();
    req.insert("cmd".into(), json!(cmd));
    let timeout = req
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .map(|ms| Duration::from_millis(ms.saturating_add(5_000)))
        .unwrap_or_else(|| Duration::from_secs(10));
    let reply = if let Some(dir) = manager.current_dir() {
        client::ask_at(dir, Value::Object(req), timeout)?
    } else {
        client::ask(Value::Object(req))?
    };
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("探针返回错误").into());
    }
    Ok(reply)
}

fn call_dynamic(manager: &mut Manager, name: &str, args: &Value) -> Result<Value, String> {
    let dir = manager
        .active_dir()
        .ok_or_else(|| format!("没有工具 {name}，且当前没有在线的代理目标"))?;
    let (host_cmd, timeout_ms) = if let Some(t) = manager.lookup_agent_tool(name) {
        (t.host_name, t.timeout_ms)
    } else if let Some(cmd) = agent::fallback_host_name(name) {
        (cmd, agent::DEFAULT_AGENT_TIMEOUT_MS)
    } else {
        return Err(format!("没有工具 {name}"));
    };
    agent::call_host_tool(&dir, &host_cmd, args, timeout_ms)
}
