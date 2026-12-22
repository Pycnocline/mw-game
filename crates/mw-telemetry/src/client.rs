//! 从别的进程连接游戏的探针，供 `mw-mcp` 和调试器窗口使用。

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::time::Duration;

pub struct Endpoint {
    pub addr: String,
    pub token: String,
}

/// 先看环境变量 `MW_PROBE_ADDR` 与 `MW_PROBE_TOKEN`，再读发现文件。
pub fn discover() -> Result<Endpoint, String> {
    if let (Ok(addr), Ok(token)) = (
        std::env::var("MW_PROBE_ADDR"),
        std::env::var("MW_PROBE_TOKEN"),
    ) {
        return Ok(Endpoint { addr, token });
    }
    let dir: PathBuf = crate::probe::default_dir();
    let file = dir.join("endpoint.json");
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
    })
}

/// 发一条请求，读一行应答。
pub fn ask(mut request: Value) -> Result<Value, String> {
    let ep = discover()?;
    request["token"] = json!(ep.token);
    let addr = ep
        .addr
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("地址无效")?;
    let mut conn = TcpStream::connect_timeout(&addr, Duration::from_secs(2))
        .map_err(|e| format!("连不上游戏探针 {addr}：{e}（游戏可能已退出）"))?;
    conn.set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    writeln!(conn, "{request}").map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(conn)
        .read_line(&mut line)
        .map_err(|e| format!("读取应答失败：{e}"))?;
    serde_json::from_str(&line).map_err(|e| format!("应答不是合法 JSON：{e}"))
}
