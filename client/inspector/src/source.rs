//! 录制从哪里来：文件，或向正在运行的游戏要一份。

use mw_telemetry::trace::Capture;
use mw_trace_model::Timeline;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 再大的文件不读，防止误选别的文件时占满内存。正常的录制只有几 MB。
const MAX_BYTES: u64 = 512 << 20;

pub fn load(path: &Path) -> Result<Timeline, String> {
    let name = path.display();
    let size = std::fs::metadata(path)
        .map_err(|e| format!("打不开 {name}：{e}"))?
        .len();
    if size > MAX_BYTES {
        return Err(format!("{name} 太大，不像录制文件"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("读不了 {name}：{e}"))?;
    let capture = Capture::decode(&bytes).map_err(|e| format!("{name}：{e}"))?;
    Ok(Timeline::new(capture))
}

/// 游戏存放录制的目录里的文件，新的在前。
pub fn recent() -> Vec<PathBuf> {
    let dir = mw_telemetry::probe::trace_dir();
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<(SystemTime, PathBuf)> = entries
        .filter(|e| e.path().extension().is_some_and(|x| x == "mwtrace"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, p)| p).collect()
}

/// 让正在运行的游戏把最近几秒存成文件，返回路径。
pub fn grab() -> Result<PathBuf, String> {
    let reply = mw_telemetry::client::ask(json!({"cmd": "trace"}))?;
    match reply["path"].as_str() {
        Some(p) => Ok(p.into()),
        None => Err(reply["error"]
            .as_str()
            .unwrap_or("游戏没有回应录制")
            .to_owned()),
    }
}
