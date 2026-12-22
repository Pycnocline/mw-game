//! 引擎调试器窗口：看时间线录制、找卡顿原因、对比两份录制、看两次运行从哪一刻起不一样。
//!
//! ```text
//! mw-inspector                     打开窗口，列出探针目录里的录制
//! mw-inspector 新.mwtrace 旧.mwtrace   打开并对比
//! mw-inspector 结果.mwstates         看 state_check 存下的状态比对
//! mw-inspector 文件 --shot 图.png   不开窗口，画一张图；加 --values 画“数值”那张表
//! ```
//!
//! 与游戏是两个进程，只经录制文件和本机探针往来。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![warn(missing_docs)]

mod app;
mod curves;
mod font;
mod lanes;
mod source;
mod state;
mod states;
mod strip;
mod tables;
mod ui;
mod view;

use state::State;
use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut shot = None;
    let mut tab = state::Tab::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        if a == "--values" {
            tab = state::Tab::Values;
        } else if a == "--shot" {
            shot = Some(PathBuf::from(args.next().ok_or("--shot 后面要跟图片路径")?));
        } else {
            files.push(a.into());
        }
    }
    let mut state = State::default();
    let mut files = files.into_iter();
    if let Some(new) = files.next() {
        state.open(&new)?;
    }
    if let Some(old) = files.next() {
        state.open_base(&old)?;
    }
    if tab != state::Tab::default() {
        state.tab = tab;
    }
    match shot {
        Some(path) => app::shot(state, &path),
        None => app::window(state),
    }
}
