//! 只读探针：回环地址上的按行 JSON 协议。
//!
//! 请求 `{"cmd":"stats","last":600,"token":"…"}`，应答一行 JSON。所有命令只读，
//! 不能改变游戏状态。端口与令牌写进发现文件 `endpoint.json`（仅当前用户可读），
//! 外置工具据此连接。

use crate::analyze;
use crate::control::{unknown_reply, write_endpoint, Extension};
use crate::hub::Telemetry;
use crate::logs::Level;
use crate::sysinfo::process_status;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const MAX_LINE: u64 = 64 * 1024;

fn num(req: &Value, key: &str, default: u64) -> u64 {
    req.get(key).and_then(Value::as_u64).unwrap_or(default)
}

const BUILTIN_COMMANDS: [&str; 14] = [
    "ping", "info", "stats", "frames", "spans", "counters", "logs", "hitches", "threads",
    "diagnose", "hotspots", "report", "trace", "tools",
];

/// 执行一条内置请求，返回应答。纯函数式，便于单元测试。
pub fn handle(hub: &Telemetry, req: &Value) -> Value {
    handle_with(hub, req, None)
}

/// 执行一条请求：先匹配内置命令，再交给扩展，最后报未知命令。
pub fn handle_with(hub: &Telemetry, req: &Value, ext: Option<&dyn Extension>) -> Value {
    let last = num(req, "last", 600) as usize;
    let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
    match cmd {
        "ping" => json!({"ok": true, "uptime_ms": hub.uptime_ms()}),
        "info" => {
            let (rss, threads) = process_status();
            json!({"ok": true, "system": hub.system().to_json(), "process": {
                "pid": std::process::id(), "rss_kb": rss, "threads": threads,
                "uptime_ms": hub.uptime_ms()}})
        }
        "stats" => json!({"ok": true, "stats": hub.stats(last).to_json()}),
        "frames" => {
            let rows: Vec<Value> = hub.recent_frames(last.min(2000)).iter().map(|f| json!({
                "frame": f.index, "t_ms": f.t_ms, "dt_ms": f.dt_us as f64 / 1000.0,
                "spans_ms": f.spans.iter().map(|(n, u)| json!([n, *u as f64 / 1000.0])).collect::<Vec<_>>(),
            })).collect();
            json!({"ok": true, "frames": rows})
        }
        "spans" => {
            let frames = hub.recent_frames(last);
            let g = hub.lock();
            let total: Vec<Value> = g
                .spans
                .iter()
                .map(|(n, t)| {
                    json!({
                "span": n, "calls": t.count, "total_ms": t.total_us as f64 / 1000.0,
                "max_ms": t.max_us as f64 / 1000.0})
                })
                .collect();
            json!({"ok": true, "window": analyze::breakdown(&frames), "since_start": total})
        }
        "counters" => {
            let g = hub.lock();
            json!({"ok": true, "gauges": g.gauges, "counters": g.counters, "frame_count": g.frame_count})
        }
        "logs" => {
            let min = req
                .get("level")
                .and_then(Value::as_str)
                .and_then(Level::parse)
                .unwrap_or(Level::Trace);
            let found = hub.lock().logs.query(
                num(req, "since", 0),
                min,
                req.get("contains").and_then(Value::as_str),
                num(req, "limit", 200).min(2000) as usize,
            );
            let rows: Vec<Value> = found
                .iter()
                .map(|e| {
                    json!({
                "seq": e.seq, "t_ms": e.t_ms, "level": e.level.name(),
                "target": e.target, "message": e.message})
                })
                .collect();
            json!({"ok": true, "logs": rows, "dropped": hub.lock().logs.dropped()})
        }
        "hitches" => {
            let frames = hub.recent_frames(last);
            let thr = req.get("threshold_ms").and_then(Value::as_f64).map_or_else(
                || analyze::default_threshold_us(&frames),
                |ms| (ms * 1000.0) as u64,
            );
            json!({"ok": true, "threshold_ms": thr as f64 / 1000.0, "hitches": analyze::hitches(&frames, thr)})
        }
        "threads" => json!({"ok": true, "cpu": hub.threads_json()}),
        "diagnose" => json!({"ok": true, "findings": analyze::diagnose(hub, last)}),
        "hotspots" => hotspots(hub, req),
        "report" => report(hub),
        "trace" => save_trace(&trace_dir(), &hub.system().extra),
        "tools" => json!({"ok": true, "tools": ext.map_or_else(|| json!([]), Extension::tools)}),
        _ => {
            if let Some(reply) = ext.and_then(|e| e.handle(req)) {
                return reply;
            }
            unknown_reply(cmd, &BUILTIN_COMMANDS, ext)
        }
    }
}

/// 热点检测：可选 `enable`、`sample_every`、`reset` 调整检测器（只影响诊断，不改游戏状态），
/// 再返回前 `top`（默认 10）名的系统、区域、站点热点。
fn hotspots(hub: &Telemetry, req: &Value) -> Value {
    let h = hub.hotspots();
    if let Some(on) = req.get("enable").and_then(Value::as_bool) {
        h.set_enabled(on);
    }
    if let Some(n) = req.get("sample_every").and_then(Value::as_u64) {
        h.set_sample_every(n.min(u64::from(u32::MAX)) as u32);
    }
    if req.get("reset").and_then(Value::as_bool) == Some(true) {
        h.reset();
    }
    h.report(num(req, "top", 10).min(200) as usize)
}

/// 把内存里最近几秒的时间线存成文件，回文件路径。文件内容太大，不走按行协议。
fn save_trace(dir: &Path, meta: &[(String, String)]) -> Value {
    if !crate::trace::recording() {
        return json!({"ok": false, "error": "这一版没有带时间线录制"});
    }
    let mut capture = crate::trace::capture();
    capture.meta = meta.to_vec();
    let path = dir.join("live.mwtrace");
    let saved = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&path, capture.encode()));
    match saved {
        Ok(()) => json!({"ok": true, "path": path}),
        Err(e) => json!({"ok": false, "error": format!("录制没有存下来：{e}")}),
    }
}

/// 完整报告：系统参数、统计、分段、计数器、诊断与最近日志。
pub fn report(hub: &Telemetry) -> Value {
    let frames = hub.recent_frames(usize::MAX);
    let thr = analyze::default_threshold_us(&frames);
    let (rss, threads) = process_status();
    let g = hub.lock();
    let logs: Vec<Value> = g.logs.query(0, Level::Trace, None, 500).iter().map(|e| json!({
        "seq": e.seq, "t_ms": e.t_ms, "level": e.level.name(), "target": e.target, "message": e.message})).collect();
    let (gauges, counters, system) = (g.gauges.clone(), g.counters.clone(), g.system.to_json());
    drop(g);
    json!({"ok": true, "system": system, "process": {"rss_kb": rss, "threads": threads},
        "stats": hub.stats(0).to_json(), "threads": hub.threads_json(), "spans": analyze::breakdown(&frames),
        "hitches": analyze::hitches(&frames, thr), "findings": analyze::diagnose(hub, 0),
        "gauges": gauges, "counters": counters, "logs": logs, "uptime_ms": hub.uptime_ms()})
}

pub fn write_report(hub: &Telemetry, path: &Path) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(&report(hub))?)
}

/// 默认发现目录。可用环境变量 `MW_PROBE_DIR` 覆盖。
pub fn default_dir() -> PathBuf {
    std::env::var_os("MW_PROBE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("mw-probe"))
}

/// 时间线录制存放的目录。
pub fn trace_dir() -> PathBuf {
    default_dir().join("trace")
}

pub struct Probe {
    pub addr: SocketAddr,
    stop: Arc<AtomicBool>,
    file: PathBuf,
}

impl Probe {
    /// 在 127.0.0.1 上监听（`port` 为 0 则自动选），并写出只读发现文件。
    pub fn start(hub: Telemetry, port: u16, dir: &Path) -> std::io::Result<Self> {
        Self::start_with(hub, port, dir, None, "unknown", false)
    }

    /// 在 127.0.0.1 上监听并可选挂接扩展命令，写出含 `kind`、`pid`、`control` 的发现文件。
    pub fn start_with(
        hub: Telemetry,
        port: u16,
        dir: &Path,
        ext: Option<Arc<dyn Extension>>,
        kind: &str,
        control: bool,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        listener.set_nonblocking(true)?;
        let addr = listener.local_addr()?;
        let (file, token) = write_endpoint(dir, addr, kind, control)?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::Builder::new()
            .name("mw-probe".into())
            .spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            let (hub, token, flag, ext) =
                                (hub.clone(), token.clone(), flag.clone(), ext.clone());
                            let _ = std::thread::Builder::new()
                                .name("mw-probe-conn".into())
                                .spawn(move || serve(conn, &hub, &token, &flag, ext.as_deref()));
                        }
                        Err(_) => std::thread::sleep(Duration::from_millis(50)),
                    }
                }
            })?;
        Ok(Self { addr, stop, file })
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.file);
    }
}

fn serve(
    conn: TcpStream,
    hub: &Telemetry,
    token: &str,
    stop: &AtomicBool,
    ext: Option<&dyn Extension>,
) {
    let _ = conn.set_nonblocking(false);
    let _ = conn.set_read_timeout(Some(Duration::from_millis(500)));
    let Ok(mut out) = conn.try_clone() else {
        return;
    };
    let mut input = BufReader::new(conn);
    let mut line = String::new();
    while !stop.load(Ordering::Relaxed) {
        match (&mut input).take(MAX_LINE).read_line(&mut line) {
            Ok(0) => return,
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue
            }
            Err(_) => return,
        }
        if !line.ends_with('\n') {
            if line.len() as u64 >= MAX_LINE {
                return;
            }
            continue;
        }
        let parsed = serde_json::from_str::<Value>(line.trim());
        line.clear();
        let reply = match parsed {
            Ok(req) if req.get("token").and_then(Value::as_str) == Some(token) => {
                handle_with(hub, &req, ext)
            }
            Ok(_) => json!({"ok": false, "error": "令牌错误"}),
            Err(e) => json!({"ok": false, "error": format!("请求不是合法 JSON：{e}")}),
        };
        if writeln!(out, "{reply}").is_err() {
            return;
        }
    }
}
