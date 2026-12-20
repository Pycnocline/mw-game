//! panic 钩子用到的取信息与报告落盘函数。

use crate::crash::{append_backtrace, write_crash_file, CrashMeta, CrashReport};
use crate::logs::LogEntry;
use crate::sysinfo::SystemInfo;
use std::backtrace::Backtrace;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 从 panic 信息中提取可读文本消息。
pub fn panic_payload_message(info: &PanicHookInfo<'_>) -> String {
    if let Some(s) = info.payload().downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".into()
    }
}

/// 格式化 panic 位置（`file:line:column`）。
pub fn format_panic_location(info: &PanicHookInfo<'_>) -> Option<String> {
    info.location()
        .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
}

/// 返回当前 Unix 秒级时间戳，用于崩溃报告文件名。
pub fn default_crash_stamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 根据 panic 信息与最近日志构建脱敏崩溃报告文本。
pub fn build_crash_from_panic(
    meta: &CrashMeta,
    sys: Option<&SystemInfo>,
    info: &PanicHookInfo<'_>,
    recent_logs: &[LogEntry],
) -> String {
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("<unnamed>");
    let location = format_panic_location(info);
    let message = panic_payload_message(info);
    let mut report = CrashReport::build(
        meta,
        sys,
        thread_name,
        location.as_deref(),
        &message,
        recent_logs,
    );
    // 在钩子内当场捕获并解析符号；发布版若剥掉了符号表，只会得到地址。
    let backtrace = Backtrace::force_capture().to_string();
    append_backtrace(&mut report, trim_hook_frames(&backtrace));
    report
}

/// 构建并原子写入崩溃报告到 `crash_dir/crash-<stamp>.txt`。
pub fn record_panic_report(
    crash_dir: &Path,
    stamp: u64,
    meta: &CrashMeta,
    sys: Option<&SystemInfo>,
    info: &PanicHookInfo<'_>,
    recent_logs: &[LogEntry],
) -> io::Result<PathBuf> {
    let report = build_crash_from_panic(meta, sys, info, recent_logs);
    write_crash_file(crash_dir, stamp, &report)
}

/// 去掉调用栈开头属于钩子自身的帧，从 panic 入口（`rust_begin_unwind`）开始；找不到时原样返回。
fn trim_hook_frames(backtrace: &str) -> &str {
    backtrace
        .find("rust_begin_unwind")
        .and_then(|at| backtrace[..at].rfind('\n').map(|nl| &backtrace[nl + 1..]))
        .unwrap_or(backtrace)
}

#[cfg(test)]
mod tests {
    use super::trim_hook_frames;

    #[test]
    fn trims_leading_hook_frames() {
        let bt = "   0: hook\n   1: std::panicking::rust_begin_unwind\n   2: user\n";
        assert_eq!(
            trim_hook_frames(bt),
            "   1: std::panicking::rust_begin_unwind\n   2: user\n"
        );
        assert_eq!(trim_hook_frames("   0: a\n"), "   0: a\n");
    }
}
