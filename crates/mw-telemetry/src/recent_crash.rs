//! 启动时检测新的崩溃报告并记录已读标记。
//!
//! 仅扫描 `crash-<stamp>.txt`，不改变崩溃报告本身格式，
//! 返回的正文经过用户路径脱敏并限制预览长度。

use crate::crash::redact_user_paths;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// 记录上次已关闭或已阅崩溃报告文件名的标记文件。
pub const LAST_SEEN_FILE: &str = ".last_seen";
/// 界面预览崩溃报告正文的字节上限。
pub const MAX_PREVIEW_BYTES: usize = 64 * 1024;

/// 检测到尚未被玩家关闭的新崩溃报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentCrash {
    /// 文件名（例如 `crash-1700000000.txt`）。
    pub file_name: String,
    /// 报告文件的完整路径。
    pub path: PathBuf,
    /// 脱敏且限制长度后的报告正文。
    pub report: String,
}

/// 解析 `crash-<stamp>.txt` 文件名中的 Unix 时间戳。
pub fn parse_crash_stamp(file_name: &str) -> Option<u64> {
    let inner = file_name.strip_prefix("crash-")?.strip_suffix(".txt")?;
    if inner.is_empty() || !inner.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    inner.parse::<u64>().ok()
}

fn read_last_seen(crash_dir: &Path) -> Option<(u64, String)> {
    let raw = fs::read_to_string(crash_dir.join(LAST_SEEN_FILE)).ok()?;
    let name = raw.trim();
    let stamp = parse_crash_stamp(name)?;
    Some((stamp, name.to_owned()))
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n...(truncated)", &s[..end])
}

/// 扫描 `crash_dir` 中最新且未读的崩溃报告；无目录、无报告或均已读时返回 `None`。
pub fn find_new_crash(crash_dir: &Path) -> Option<RecentCrash> {
    let read = fs::read_dir(crash_dir).ok()?;
    let mut latest: Option<(u64, String, PathBuf)> = None;
    for entry in read.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().into_string().ok() else {
            continue;
        };
        let Some(stamp) = parse_crash_stamp(&name) else {
            continue;
        };
        let replace = match &latest {
            None => true,
            Some((cur_stamp, cur_name, _)) => (stamp, name.as_str()) > (*cur_stamp, cur_name),
        };
        if replace {
            latest = Some((stamp, name, path));
        }
    }
    let (stamp, file_name, path) = latest?;
    if let Some((seen_stamp, seen_name)) = read_last_seen(crash_dir) {
        if (stamp, file_name.as_str()) <= (seen_stamp, seen_name.as_str()) {
            return None;
        }
    }
    let raw = fs::read_to_string(&path).ok()?;
    let report = truncate_utf8(&redact_user_paths(&raw), MAX_PREVIEW_BYTES);
    Some(RecentCrash {
        file_name,
        path,
        report,
    })
}

/// 将指定崩溃报告文件名原子写入 `.last_seen`，避免下次启动重复提示。
///
/// 仅接受合法的 `crash-<stamp>.txt` 文件名；若已记录更新的报告，则不回退标记。
pub fn mark_crash_seen(crash_dir: &Path, file_name: &str) -> io::Result<()> {
    let Some(stamp) = parse_crash_stamp(file_name) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid crash report file name",
        ));
    };
    if let Some((seen_stamp, seen_name)) = read_last_seen(crash_dir) {
        if (stamp, file_name) <= (seen_stamp, seen_name.as_str()) {
            return Ok(());
        }
    }
    fs::create_dir_all(crash_dir)?;
    let final_path = crash_dir.join(LAST_SEEN_FILE);
    let tmp_path = crash_dir.join(format!(".last_seen-{}.tmp", std::process::id()));
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(file_name.as_bytes())?;
        f.sync_all()?;
    }
    let _ = fs::remove_file(&final_path);
    if let Err(err) = fs::rename(&tmp_path, &final_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}
