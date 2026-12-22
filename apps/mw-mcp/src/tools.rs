//! 工具清单与调用。

use mw_telemetry::client;
use serde_json::{json, Value};

fn int(desc: &str) -> Value {
    json!({"type": "integer", "description": desc})
}

fn tool(name: &str, desc: &str, props: Value) -> Value {
    json!({"name": name, "description": desc,
        "inputSchema": {"type": "object", "properties": props}})
}

pub fn list() -> Vec<Value> {
    let last = || json!({"last": int("只看最近多少帧，默认 600；0 表示全部保留的帧")});
    vec![
        tool("mw_status", "游戏探针是否可连接，以及运行时长。", json!({})),
        tool("mw_info", "CPU、GPU、内存、系统、驱动、后端、构建与窗口参数，以及进程内存和线程数。调试前先读它。", json!({})),
        tool("mw_frame_stats", "帧率与帧时间统计：平均、1% 低帧、p50/p95/p99、最大值、标准差。", last()),
        tool("mw_frames", "逐帧记录（帧号、时间、帧时间、各分段耗时），最多 2000 帧。", last()),
        tool("mw_spans", "各分段（网格生成、绘制、模拟等）的平均耗时、占比和最大值。", last()),
        tool("mw_hitches", "卡顿帧列表，含最慢分段和未归属的耗时。",
            json!({"last": int("最近多少帧"), "threshold_ms": {"type": "number", "description": "阈值毫秒；默认中位数三倍且不低于 20"}})),
        tool("mw_threads", "逐线程 CPU 占用（每秒刷新）：区分瓶颈在主线程、流式加载还是网格线程。仅 Linux。", json!({})),
        tool("mw_counters", "游戏登记的计数器和量表（区块数、实体数、上传字节、显存等）。", json!({})),
        tool("mw_logs", "拉取游戏日志。用 since 传上次最大序号做增量。", json!({
            "since": int("只要序号大于它的日志"), "level": {"type": "string", "enum": ["trace","debug","info","warn","error"]},
            "contains": {"type": "string", "description": "消息或模块名包含的文字"}, "limit": int("最多条数，默认 200")})),
        tool("mw_hotspots", "tick 热点：按系统、64 格区域、单台机器（系统 id+坐标）排名的每拍耗时与工作量 Top-N。服务端默认不开检测，先传 enable=true，跑一阵再读。区域与机器级按 sample_every 拍抽样。",
            json!({"top": int("每类取前多少名，默认 10"), "enable": {"type": "boolean", "description": "开启或关闭检测"},
                "sample_every": int("区域与机器级抽样间隔（拍），默认 16，1 为每拍"), "reset": {"type": "boolean", "description": "先清空累计数据再读"}})),
        tool("mw_diagnose", "自动诊断：整体帧率、卡顿、不稳定、最耗时分段、未埋点时间。先看它再深挖。", last()),
        tool("mw_report", "一次取回完整报告（系统、统计、分段、卡顿、计数器、诊断、日志）。", json!({})),
        tool("mw_read_report", "读取游戏退出时写出的报告文件，用于游戏已关闭后的分析。", json!({"path": {"type": "string", "description": "报告文件路径"}})),
    ]
}

const FORWARD: [(&str, &str); 11] = [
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
];

/// 成功返回结果文本，失败返回错误文本。
pub fn call(name: &str, args: &Value) -> Result<String, String> {
    let pretty = |v: &Value| serde_json::to_string_pretty(v).unwrap_or_default();
    if name == "mw_read_report" {
        let path = args["path"].as_str().ok_or("缺少 path")?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("读不了 {path}：{e}"))?;
        return serde_json::from_str::<Value>(&text)
            .map(|v| pretty(&v))
            .map_err(|e| format!("报告不是合法 JSON：{e}"));
    }
    let cmd = if name == "mw_report" {
        "report"
    } else {
        FORWARD
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
            .ok_or_else(|| format!("没有工具 {name}"))?
    };
    let mut req = args.as_object().cloned().unwrap_or_default();
    req.insert("cmd".into(), json!(cmd));
    let reply = client::ask(Value::Object(req))?;
    if reply["ok"] == json!(false) {
        return Err(reply["error"].as_str().unwrap_or("探针返回错误").into());
    }
    Ok(pretty(&reply))
}
