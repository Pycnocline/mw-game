//! 宿主诊断会话与 panic 钩子安装。
//!
//! 仅依赖标准库与本包原语，不创建后台线程，不含 `unsafe`。
//! 负责从环境变量或配置解析 [`LogFilter`]、打开 [`RollingFileLog`]、
//! 并在进程 panic 时采集线程名、位置、消息、脱敏后的硬件摘要与最近日志，
//! 原子写入崩溃报告文件后向标准错误输出脱敏路径，同时串联原有 panic 钩子。

use crate::crash::{redact_user_paths, write_crash_file, CrashMeta, CrashReport};
use crate::file_log::{LogFilter, RollingFileLog};
use crate::hub::Telemetry;
use crate::logs::{Level, LogEntry};
use crate::sysinfo::SystemInfo;
use std::cell::Cell;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

fn lock_unpoison<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// 默认日志过滤环境变量名。
pub const DEFAULT_LOG_ENV: &str = "MW_LOG";
/// 默认单个滚动日志文件大小上限（2 MiB）。
pub const DEFAULT_LOG_MAX_BYTES: u64 = 2 * 1024 * 1024;
/// 默认保留的历史滚动日志个数。
pub const DEFAULT_LOG_MAX_FILES: usize = 5;
/// 崩溃报告默认附带的最近日志条数上限。
pub const DEFAULT_CRASH_LOG_LIMIT: usize = 200;

thread_local! {
    static IN_PANIC_HOOK: Cell<bool> = const { Cell::new(false) };
}

/// 诊断会话初始化配置。
#[derive(Clone, Debug)]
pub struct DiagConfig {
    /// 滚动日志文件路径。
    pub log_path: PathBuf,
    /// 崩溃报告输出目录。
    pub crash_dir: PathBuf,
    /// 日志过滤表达式（如 `"info,mw_save=debug"`）。
    pub log_spec: String,
    /// 单个日志文件字节上限。
    pub max_bytes: u64,
    /// 历史备份数量（`.1`..`.max_files`）。
    pub max_files: usize,
    /// 崩溃报告附带的最近日志条数。
    pub crash_log_limit: usize,
    /// 会话元数据（仅记录 `has_seed` 布尔值，不含种子明文）。
    pub meta: CrashMeta,
}

impl DiagConfig {
    /// 使用默认字节上限、备份数与 `"info"` 过滤级别构造配置。
    pub fn new(
        log_path: impl Into<PathBuf>,
        crash_dir: impl Into<PathBuf>,
        meta: CrashMeta,
    ) -> Self {
        Self {
            log_path: log_path.into(),
            crash_dir: crash_dir.into(),
            log_spec: "info".into(),
            max_bytes: DEFAULT_LOG_MAX_BYTES,
            max_files: DEFAULT_LOG_MAX_FILES,
            crash_log_limit: DEFAULT_CRASH_LOG_LIMIT,
            meta,
        }
    }
}

/// 解析日志过滤表达式；缺省或非法时回退到默认 `Level::Info`。
pub fn parse_log_filter(spec: Option<&str>) -> LogFilter {
    spec.and_then(|s| LogFilter::parse(s).ok())
        .unwrap_or_else(|| LogFilter::new(Level::Info))
}

/// 从指定环境变量读取并解析日志过滤表达式；未设置或非法时回退到 `info`。
pub fn log_filter_from_env(var: &str) -> LogFilter {
    let raw = std::env::var(var).ok();
    parse_log_filter(raw.as_deref())
}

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
    CrashReport::build(
        meta,
        sys,
        thread_name,
        location.as_deref(),
        &message,
        recent_logs,
    )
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

/// 宿主共享的诊断会话，管理滚动日志、元数据与 panic 报告写入。
pub struct DiagSession {
    filter: LogFilter,
    log: Mutex<Option<RollingFileLog>>,
    crash_dir: PathBuf,
    crash_log_limit: usize,
    meta: Mutex<CrashMeta>,
    hub: Mutex<Option<Telemetry>>,
    fallback_sys: SystemInfo,
}

impl DiagSession {
    /// 创建诊断会话；日志文件打开失败时仅向标准错误输出脱敏提示，不中断启动。
    pub fn new(cfg: DiagConfig, hub: Option<Telemetry>) -> Self {
        let filter = parse_log_filter(Some(&cfg.log_spec));
        let log = match RollingFileLog::open(&cfg.log_path, cfg.max_bytes, cfg.max_files) {
            Ok(file) => Some(file),
            Err(err) => {
                let p = redact_user_paths(&cfg.log_path.display().to_string());
                let e = redact_user_paths(&err.to_string());
                eprintln!("无法打开日志文件 {p}：{e}");
                None
            }
        };
        let fallback_sys = hub
            .as_ref()
            .map(Telemetry::system)
            .unwrap_or_else(SystemInfo::collect);
        Self {
            filter,
            log: Mutex::new(log),
            crash_dir: cfg.crash_dir,
            crash_log_limit: cfg.crash_log_limit,
            meta: Mutex::new(cfg.meta),
            hub: Mutex::new(hub),
            fallback_sys,
        }
    }

    /// 返回当前生效的日志过滤器。
    pub fn filter(&self) -> &LogFilter {
        &self.filter
    }

    /// 绑定遥测中枢，用于崩溃时读取最新 `LogRing` 与硬件摘要。
    pub fn attach_hub(&self, hub: Telemetry) {
        *lock_unpoison(&self.hub) = Some(hub);
    }

    /// 更新是否设置了显式世界种子（仅布尔值）。
    pub fn set_has_seed(&self, has_seed: bool) {
        lock_unpoison(&self.meta).has_seed = has_seed;
    }

    /// 更新已挂载模块名列表。
    pub fn set_modules(&self, modules: Vec<String>) {
        lock_unpoison(&self.meta).modules = modules;
    }

    /// 替换完整会话元数据。
    pub fn set_meta(&self, meta: CrashMeta) {
        *lock_unpoison(&self.meta) = meta;
    }

    /// 按过滤器将已有日志条目写入滚动日志文件。
    pub fn log_entry(&self, entry: &LogEntry) {
        if let Some(file) = lock_unpoison(&self.log).as_mut() {
            let _ = file.write_entry(&self.filter, entry);
        }
    }

    /// 记录一条日志；若已绑定遥测中枢则同时写入内存日志环。
    pub fn log(&self, level: Level, target: &str, message: &str) {
        let from_hub = lock_unpoison(&self.hub).as_ref().and_then(|h| {
            h.log(level, target, message);
            h.recent_logs(1).into_iter().next()
        });
        let entry = from_hub.unwrap_or_else(|| LogEntry {
            seq: 0,
            t_ms: 0,
            level,
            target: target.into(),
            message: message.into(),
        });
        self.log_entry(&entry);
    }

    /// 读取最近日志快照（未绑定中枢时返回空列表）。
    pub fn recent_logs(&self) -> Vec<LogEntry> {
        lock_unpoison(&self.hub)
            .as_ref()
            .map(|h| h.recent_logs(self.crash_log_limit))
            .unwrap_or_default()
    }

    /// 返回当前可用的系统硬件摘要。
    pub fn system_info(&self) -> SystemInfo {
        lock_unpoison(&self.hub)
            .as_ref()
            .map(Telemetry::system)
            .unwrap_or_else(|| self.fallback_sys.clone())
    }

    /// 针对一次 panic 生成并原子写入脱敏崩溃报告。
    pub fn write_panic_report(&self, info: &PanicHookInfo<'_>) -> io::Result<PathBuf> {
        let meta = lock_unpoison(&self.meta).clone();
        let (sys, logs) = (self.system_info(), self.recent_logs());
        let loc = format_panic_location(info)
            .map(|s| redact_user_paths(&s))
            .unwrap_or_else(|| "<unknown>".into());
        let message = format!(
            "panic at {loc}: {}",
            redact_user_paths(&panic_payload_message(info))
        );
        self.log_entry(&LogEntry {
            seq: 0,
            t_ms: 0,
            level: Level::Error,
            target: "panic".into(),
            message,
        });
        record_panic_report(
            &self.crash_dir,
            default_crash_stamp(),
            &meta,
            Some(&sys),
            info,
            &logs,
        )
    }

    /// 安装全局 panic 钩子：写入脱敏崩溃报告并向标准错误输出脱敏路径，然后串联旧钩子。
    pub fn install_panic_hook(self: &Arc<Self>) {
        let (session, prev) = (Arc::clone(self), std::panic::take_hook());
        std::panic::set_hook(Box::new(move |info| {
            if !IN_PANIC_HOOK.with(|flag| flag.replace(true)) {
                match session.write_panic_report(info) {
                    Ok(path) => eprintln!(
                        "崩溃报告已写入：{}",
                        redact_user_paths(&path.display().to_string())
                    ),
                    Err(err) => {
                        eprintln!("写入崩溃报告失败：{}", redact_user_paths(&err.to_string()))
                    }
                }
                IN_PANIC_HOOK.with(|flag| flag.set(false));
            }
            prev(info);
        }));
    }
}
