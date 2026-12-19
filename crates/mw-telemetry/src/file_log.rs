//! 分级日志过滤与跨平台滚动日志文件。
//!
//! 只依赖标准库，不启动后台线程，可在桌面端与无头运行环境中共用。
//! 写入前可按模块前缀过滤级别；达到字节上限时按 `.1`..`.max_files` 轮转，
//! 并在重命名前移除目标文件以兼容 Windows 文件系统。

use crate::logs::{Level, LogEntry};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// 按默认级别与模块前缀覆盖规则过滤日志。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogFilter {
    default: Level,
    overrides: BTreeMap<String, Level>,
}

impl Default for LogFilter {
    fn default() -> Self {
        Self::new(Level::Info)
    }
}

impl LogFilter {
    /// 创建只包含默认级别的过滤器。
    pub fn new(default: Level) -> Self {
        Self {
            default,
            overrides: BTreeMap::new(),
        }
    }

    /// 返回默认日志级别。
    pub fn default_level(&self) -> Level {
        self.default
    }

    /// 设置或覆盖某个模块前缀的最小输出级别。
    pub fn set_override(&mut self, prefix: impl Into<String>, level: Level) {
        self.overrides.insert(prefix.into(), level);
    }

    /// 解析形如 `"warn,mw_save=debug,mw_network=info"` 的过滤表达式。
    ///
    /// 级别名不区分大小写，与 [`Level::parse`] 一致。空字符串返回默认 [`Level::Info`]。
    /// 若出现非法级别名或空的模块前缀，则返回错误描述。
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut filter = Self::default();
        for raw in spec.split(',') {
            let item = raw.trim();
            if item.is_empty() {
                continue;
            }
            if let Some((target, level_str)) = item.split_once('=') {
                let target = target.trim();
                if target.is_empty() {
                    return Err(format!("空模块前缀: {item:?}"));
                }
                let level = parse_level_or_err(level_str.trim())?;
                filter.overrides.insert(target.to_string(), level);
            } else {
                filter.default = parse_level_or_err(item)?;
            }
        }
        Ok(filter)
    }

    /// 判断目标模块在指定级别下是否允许写入。
    ///
    /// 匹配规则为最长前缀匹配；若无任何前缀命中，则回退到默认级别。
    pub fn allows(&self, target: &str, level: Level) -> bool {
        let threshold = self
            .overrides
            .iter()
            .filter(|(prefix, _)| target.starts_with(prefix.as_str()))
            .max_by_key(|(prefix, _)| prefix.len())
            .map(|(_, &lvl)| lvl)
            .unwrap_or(self.default);
        level >= threshold
    }
}

fn parse_level_or_err(s: &str) -> Result<Level, String> {
    Level::parse(s).ok_or_else(|| format!("未知日志级别: {s:?}"))
}

/// 按文件大小轮转的纯文本日志写入器。
pub struct RollingFileLog {
    path: PathBuf,
    max_bytes: u64,
    max_files: usize,
    size: u64,
    file: Option<File>,
}

impl RollingFileLog {
    /// 打开或创建滚动日志文件；若父目录不存在则自动创建。
    ///
    /// 若文件已存在，会按追加方式打开并延续其现有字节计数。
    /// `max_bytes` 至少为 1 字节；`max_files` 为保留的历史备份个数（`.1`..`.max_files`）。
    pub fn open(path: impl Into<PathBuf>, max_bytes: u64, max_files: usize) -> io::Result<Self> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let size = file.metadata()?.len();
        Ok(Self {
            path,
            max_bytes: max_bytes.max(1),
            max_files,
            size,
            file: Some(file),
        })
    }

    /// 返回当前活动日志文件路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 返回当前活动日志文件已记录的字节数。
    pub fn current_bytes(&self) -> u64 {
        self.size
    }

    /// 写入一行日志（统一使用 LF 换行）；超过阈值前先轮转。
    pub fn write_line(&mut self, line: &str) -> io::Result<()> {
        let clean = line.trim_end_matches(['\r', '\n']);
        let needed = clean.len() as u64 + 1;
        if self.size > 0 && self.size.saturating_add(needed) > self.max_bytes {
            self.rotate()?;
        }
        let file = self.ensure_file()?;
        file.write_all(clean.as_bytes())?;
        file.write_all(b"\n")?;
        file.flush()?;
        self.size = self.size.saturating_add(needed);
        Ok(())
    }

    /// 若 `entry` 通过 `filter`，将其格式化为单行并写入文件，返回是否实际写入。
    pub fn write_entry(&mut self, filter: &LogFilter, entry: &LogEntry) -> io::Result<bool> {
        if !filter.allows(&entry.target, entry.level) {
            return Ok(false);
        }
        let line = format_entry(entry);
        self.write_line(&line)?;
        Ok(true)
    }

    fn ensure_file(&mut self) -> io::Result<&mut File> {
        if self.file.is_none() {
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?;
            self.size = file.metadata()?.len();
            self.file = Some(file);
        }
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("日志文件未打开"))
    }

    fn backup_path(&self, index: usize) -> PathBuf {
        let mut raw = self.path.as_os_str().to_os_string();
        raw.push(format!(".{index}"));
        PathBuf::from(raw)
    }

    fn rotate(&mut self) -> io::Result<()> {
        // 先关闭并释放句柄，避免 Windows 上重命名正在打开的文件失败。
        if let Some(mut file) = self.file.take() {
            let _ = file.flush();
        }
        if self.max_files == 0 {
            remove_if_exists(&self.path)?;
        } else {
            remove_if_exists(&self.backup_path(self.max_files))?;
            for i in (1..self.max_files).rev() {
                let src = self.backup_path(i);
                let dst = self.backup_path(i + 1);
                if src.exists() {
                    let _ = fs::remove_file(&dst);
                    fs::rename(&src, &dst)?;
                }
            }
            if self.path.exists() {
                let dst = self.backup_path(1);
                let _ = fs::remove_file(&dst);
                fs::rename(&self.path, &dst)?;
            }
        }
        let fresh = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)?;
        self.size = 0;
        self.file = Some(fresh);
        Ok(())
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn format_entry(entry: &LogEntry) -> String {
    let target = escape_newlines(&entry.target);
    let message = escape_newlines(&entry.message);
    format!(
        "[{}ms] [{}] [{}] #{} {}",
        entry.t_ms,
        entry.level.name().to_ascii_uppercase(),
        target,
        entry.seq,
        message
    )
}

fn escape_newlines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}
