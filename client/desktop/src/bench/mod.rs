//! 桌面端 `--bench` 命令行入口：复用 `mw_play::bench`，支持 headless 与 desktop 两种模式。

mod desktop;
mod desktop_run;

use mw_play::bench::{parse_args, run_headless, to_json, to_markdown, BenchMode};
use std::fs;
use std::path::Path;

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(path, content).map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}

pub fn run(
    raw_args: &[std::ffi::OsString],
    compat: bool,
    tier: mw_graphics::voxel::pack::Tier,
) -> Result<(), String> {
    let args: Vec<String> = raw_args
        .iter()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| s != "--compat" && s != "--high" && s != "--low")
        .collect();
    let cfg = parse_args(&args)?;
    if cfg.mode == BenchMode::Headless {
        let report = run_headless(&cfg)?;
        let json = to_json(&report);
        let md = to_markdown(&report);
        if let Some(path) = &cfg.out_json {
            write_file(path, &json)?;
        }
        if let Some(path) = &cfg.out_md {
            write_file(path, &md)?;
        }
        println!("{md}");
        return Ok(());
    }
    desktop::run(&cfg, compat, tier)
}
