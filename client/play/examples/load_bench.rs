//! 无图形 ADR 0005 加载速度与连续探索基准命令行入口。

use mw_play::bench::{parse_args, run_headless, to_json, to_markdown};
use std::fs;
use std::process::ExitCode;

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = parse_args(&args)?;
    let report = run_headless(&cfg)?;
    let json = to_json(&report);
    let md = to_markdown(&report);
    if let Some(path) = &cfg.out_json {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, &json).map_err(|e| format!("写入 {} 失败: {e}", path.display()))?;
    }
    if let Some(path) = &cfg.out_md {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, &md).map_err(|e| format!("写入 {} 失败: {e}", path.display()))?;
    }
    println!("{md}");
    if let Some(first) = report.explores.iter().find(|e| {
        e.clip_through_events > 0
            || e.rollback_count > 0
            || e.duplicate_delivery_count.unwrap_or(0) > 0
    }) {
        eprintln!(
            "警告：连续探索检测到缺陷 (threads={}, clip={}, rollback={}, dup={:?})",
            first.threads,
            first.clip_through_events,
            first.rollback_count,
            first.duplicate_delivery_count
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("load_bench 失败：{e}");
            ExitCode::FAILURE
        }
    }
}
