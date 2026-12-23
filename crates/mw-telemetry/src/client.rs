//! 从别的进程连接游戏的探针，供 `mw-mcp` 和调试器窗口使用。

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 探针发现信息。
pub struct Endpoint {
    pub addr: String,
    pub token: String,
    pub kind: Option<String>,
    pub pid: Option<u32>,
    pub control: bool,
}

/// 从指定目录或发现文件读取探针连接信息。
pub fn discover_at(dir_or_endpoint: &Path) -> Result<Endpoint, String> {
    let file: PathBuf = if dir_or_endpoint.is_file()
        || (!dir_or_endpoint.is_dir()
            && dir_or_endpoint
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json")))
    {
        dir_or_endpoint.to_path_buf()
    } else {
        dir_or_endpoint.join("endpoint.json")
    };
    let text = std::fs::read_to_string(&file).map_err(|_| {
        format!(
            "找不到 {}：游戏没有运行，或没有带 --probe 启动",
            file.display()
        )
    })?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("发现文件损坏：{e}"))?;
    Ok(Endpoint {
        addr: v["addr"].as_str().ok_or("发现文件缺少 addr")?.into(),
        token: v["token"].as_str().ok_or("发现文件缺少 token")?.into(),
        kind: v.get("kind").and_then(Value::as_str).map(String::from),
        pid: v
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok()),
        control: v.get("control").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// 先看环境变量 `MW_PROBE_ADDR` 与 `MW_PROBE_TOKEN`，再读默认发现目录。
pub fn discover() -> Result<Endpoint, String> {
    if let (Ok(addr), Ok(token)) = (
        std::env::var("MW_PROBE_ADDR"),
        std::env::var("MW_PROBE_TOKEN"),
    ) {
        return Ok(Endpoint {
            addr,
            token,
            kind: None,
            pid: None,
            control: false,
        });
    }
    discover_at(&crate::probe::default_dir())
}

fn send_request(ep: &Endpoint, mut request: Value, timeout: Duration) -> Result<Value, String> {
    request["token"] = json!(ep.token);
    let addr = ep
        .addr
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("地址无效")?;
    let mut conn = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("连不上游戏探针 {addr}：{e}（游戏可能已退出）"))?;
    conn.set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    writeln!(conn, "{request}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(conn)
        .read_line(&mut line)
        .map_err(|e| format!("读取应答失败：{e}"))?;
    serde_json::from_str(&line).map_err(|e| format!("应答不是合法 JSON：{e}"))
}

/// 向指定目录或发现文件的探针发一条请求，读一行应答，使用调用方指定的超时。
pub fn ask_at(dir_or_endpoint: &Path, request: Value, timeout: Duration) -> Result<Value, String> {
    let ep = discover_at(dir_or_endpoint)?;
    send_request(&ep, request, timeout)
}

/// 发一条请求到默认探针，读一行应答。请求若含 `timeout_ms`，会据此放宽读取超时。
pub fn ask(request: Value) -> Result<Value, String> {
    let ep = discover()?;
    let timeout = request
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .map(|ms| Duration::from_millis(ms.saturating_add(5_000)))
        .unwrap_or_else(|| Duration::from_secs(10));
    send_request(&ep, request, timeout)
}
