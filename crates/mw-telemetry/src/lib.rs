//! 运行时遥测：帧时间、分段耗时、计数器、日志环和系统参数。
//!
//! 不依赖窗口或图形库，项目内只依赖录制模块 `mw-trace`。游戏进程持有一个 [`Telemetry`]，
//! 在主循环里调用 [`Telemetry::frame`]、[`Telemetry::span`]，把渲染器报告的
//! 显卡信息交给 [`Telemetry::set_gpu`]。只读探针 [`probe`] 在本机回环地址上
//! 按行收发 JSON，供外置工具（如 `mw-mcp`）动态查询；也可以在退出时写出整份报告。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod analyze;
pub mod client;
pub mod control;
pub mod crash;
pub mod file_log;
pub mod hook;
pub mod hotspot;
pub mod hub;
pub mod logs;
mod memory_os;
pub mod panic_report;
pub mod probe;
pub mod recent_crash;
pub mod stats;
pub mod sysinfo;
pub mod threads;
mod threads_os;

pub use control::{Extension, Mailbox};
pub use hook::{DiagConfig, DiagSession};
pub use hub::{Frame, SpanGuard, Telemetry};
pub use logs::{Level, LogEntry};
pub use memory_os::process_memory;
/// 时间线录制。打点用 `mw_telemetry::trace::zone!`，要打开特性 `trace` 才会编译进来。
pub use mw_trace as trace;
pub use recent_crash::RecentCrash;
pub use stats::FrameStats;
pub use sysinfo::{GpuInfo, SystemInfo};
