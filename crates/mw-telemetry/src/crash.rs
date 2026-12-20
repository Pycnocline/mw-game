//! 崩溃报告构建、用户路径脱敏与原子落盘。
//!
//! 报告仅记录排查所需的版本、平台、模块列表、硬件摘要与最近脱敏日志，
//! 不写入主机名、用户名、完整用户目录或世界种子明文。

use crate::logs::LogEntry;
use crate::sysinfo::SystemInfo;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const HOME_PLACEHOLDER: &str = "<HOME>";

/// 写入崩溃报告所需的会话元数据（不含个人身份信息或种子明文）。
#[derive(Clone, Debug, Default)]
pub struct CrashMeta {
    /// 程序版本号。
    pub version: String,
    /// 操作系统标识（如 `linux`、`macos`、`windows`）。
    pub os: String,
    /// 处理器架构（如 `x86_64`、`aarch64`）。
    pub arch: String,
    /// 当前会话是否设置了显式世界种子（仅布尔值）。
    pub has_seed: bool,
    /// 已安装的模块名称列表。
    pub modules: Vec<String>,
    /// 构建所对应的提交号；未注入时留空。
    pub commit: String,
    /// 其他会话信息（玩法包版本、世界配置摘要、内存转储文件名等），键值由宿主自选。
    /// 不得放入世界种子明文或个人信息；值会经过用户路径脱敏。
    pub extra: Vec<(String, String)>,
}

/// 崩溃诊断报告构建入口。
pub struct CrashReport;

impl CrashReport {
    /// 构建纯文本崩溃报告；会对线程名、位置、消息及每条日志执行用户路径脱敏。
    pub fn build(
        meta: &CrashMeta,
        sys: Option<&SystemInfo>,
        thread: &str,
        location: Option<&str>,
        message: &str,
        recent_logs: &[LogEntry],
    ) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "=== Crash Report ===");
        let _ = writeln!(out, "version: {}", meta.version);
        let _ = writeln!(out, "os: {}", meta.os);
        let _ = writeln!(out, "arch: {}", meta.arch);
        if !meta.commit.is_empty() {
            let _ = writeln!(out, "commit: {}", meta.commit);
        }
        let _ = writeln!(out, "has_seed: {}", meta.has_seed);
        let _ = writeln!(out, "modules: {}", meta.modules.join(", "));
        for (key, value) in &meta.extra {
            let _ = writeln!(out, "{}: {}", one_line(key), one_line(value));
        }
        if let Some(info) = sys {
            write_system_summary(&mut out, info);
        }
        let _ = writeln!(out, "thread: {}", redact_user_paths(thread));
        let loc = location.map(redact_user_paths);
        let _ = writeln!(out, "location: {}", loc.as_deref().unwrap_or("<unknown>"));
        let _ = writeln!(out, "message: {}", redact_user_paths(message));
        let _ = writeln!(out, "--- Recent Logs ({}) ---", recent_logs.len());
        for entry in recent_logs {
            let target = redact_user_paths(&entry.target);
            let msg = redact_user_paths(&entry.message);
            let _ = writeln!(
                out,
                "[{}ms] [{}] [{}] #{} {}",
                entry.t_ms,
                entry.level.name().to_ascii_uppercase(),
                target,
                entry.seq,
                msg
            );
        }
        out
    }
}

fn write_system_summary(out: &mut String, sys: &SystemInfo) {
    let _ = writeln!(out, "--- System ---");
    if !sys.os_version.is_empty() {
        let _ = writeln!(out, "os_version: {}", redact_user_paths(&sys.os_version));
    }
    if !sys.kernel.is_empty() {
        let _ = writeln!(out, "kernel: {}", redact_user_paths(&sys.kernel));
    }
    if !sys.cpu_model.is_empty() {
        let _ = writeln!(out, "cpu_model: {}", redact_user_paths(&sys.cpu_model));
    }
    let _ = writeln!(out, "cpu_logical: {}", sys.cpu_logical);
    if let Some(mem_kb) = sys.mem_total_kb {
        let _ = writeln!(out, "memory_total_mb: {}", mem_kb / 1024);
    }
    if let Some(gpu) = &sys.gpu {
        let _ = writeln!(
            out,
            "gpu: {} ({}, {})",
            redact_user_paths(&gpu.name),
            gpu.backend,
            redact_user_paths(&gpu.driver)
        );
        let _ = writeln!(
            out,
            "gpu_ids: {:#06x}:{:#06x} {}",
            gpu.vendor_id,
            gpu.device_id,
            one_line(&gpu.device_type)
        );
        if !gpu.driver_info.is_empty() {
            let _ = writeln!(out, "gpu_driver_info: {}", one_line(&gpu.driver_info));
        }
    }
}

/// 脱敏并压成一行，防止值里的换行冒充报告中的其他字段。
fn one_line(text: &str) -> String {
    redact_user_paths(text).replace(['\r', '\n'], " ")
}

/// 在报告末尾追加调用栈；整段先脱敏，行首统一缩进。
pub fn append_backtrace(report: &mut String, backtrace: &str) {
    let _ = writeln!(report, "--- Backtrace ---");
    for line in redact_user_paths(backtrace).lines() {
        let _ = writeln!(report, "{line}");
    }
}

/// 将文本中的用户主目录路径脱敏为 `<HOME>`，并保留后续子路径。
///
/// 支持 `/home/<user>`、`/Users/<user>` 以及 Windows 盘符路径 `C:\Users\<user>` /
/// `C:/Users/<user>`（盘符与 `Users` 目录名不区分大小写）。
/// 若前缀后没有有效的用户名片段（如仅 `/home/`、`C:\Users\`、`.` 或 `..`），则保持原样。
pub fn redact_user_paths(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut copied = 0usize;

    while i < bytes.len() {
        if let Some(end) = match_home_span(bytes, i) {
            out.push_str(&input[copied..i]);
            out.push_str(HOME_PLACEHOLDER);
            i = end;
            copied = end;
            continue;
        }
        let Some(ch) = input[i..].chars().next() else {
            break;
        };
        i += ch.len_utf8();
    }
    out.push_str(&input[copied..]);
    out
}

fn match_home_span(bytes: &[u8], i: usize) -> Option<usize> {
    if i > 0 && bytes[i - 1].is_ascii_alphanumeric() {
        return None;
    }
    let rest = &bytes[i..];
    let prefix_len = if rest.starts_with(b"/home/") {
        6
    } else if rest.len() >= 7
        && rest[0] == b'/'
        && rest[1..6].eq_ignore_ascii_case(b"users")
        && rest[6] == b'/'
    {
        7
    } else if is_windows_users_prefix(rest) {
        9
    } else {
        return None;
    };
    let user_start = i + prefix_len;
    let user_end = find_user_end(bytes, user_start);
    let user = &bytes[user_start..user_end];
    if user.is_empty() || user == b"." || user == b".." {
        return None;
    }
    Some(user_end)
}

fn is_windows_users_prefix(rest: &[u8]) -> bool {
    rest.len() >= 9
        && rest[0].is_ascii_alphabetic()
        && rest[1] == b':'
        && is_sep(rest[2])
        && rest[3..8].eq_ignore_ascii_case(b"users")
        && is_sep(rest[8])
}

fn is_sep(b: u8) -> bool {
    b == b'/' || b == b'\\'
}

fn find_user_end(bytes: &[u8], start: usize) -> usize {
    let mut j = start;
    while j < bytes.len() {
        let b = bytes[j];
        if is_sep(b)
            || b.is_ascii_whitespace()
            || matches!(
                b,
                b'"' | b'\'' | b')' | b']' | b'}' | b',' | b';' | b'>' | b':' | b'\0'
            )
        {
            break;
        }
        j += 1;
    }
    j
}

/// 将崩溃报告原子写入 `dir/crash-<stamp>.txt`。
///
/// 若 `dir` 不存在会先创建；先写入同目录临时文件，再移除同名旧文件并重命名，
/// 以兼容 Windows 上的覆盖语义。
pub fn write_crash_file(dir: &Path, stamp: u64, report: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let final_path = dir.join(format!("crash-{stamp}.txt"));
    let tmp_path = dir.join(format!(".crash-{stamp}.tmp"));
    {
        let mut file = File::create(&tmp_path)?;
        file.write_all(report.as_bytes())?;
        file.sync_all()?;
    }
    let _ = fs::remove_file(&final_path);
    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(final_path)
}
