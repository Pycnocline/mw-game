//! 宿主诊断会话与 panic 钩子安装。
//!
//! 仅依赖标准库与本包原语，不创建后台线程，不含 `unsafe`。
//! 负责从环境变量或配置解析 [`LogFilter`]、打开 [`RollingFileLog`]、
//! 并在进程 panic 时采集线程名、位置、消息、脱敏后的硬件摘要与最近日志，
//! 原子写入崩溃报告文件后向标准错误输出脱敏路径，同时串联原有 panic 钩子。

use crate::crash::{redact_user_paths, CrashMeta};
use crate::file_log::{LogFilter, RollingFileLog};
use crate::hub::Telemetry;
use crate::logs::{Level, LogEntry};
pub use crate::panic_report::{
    build_crash_from_panic, default_crash_stamp, format_panic_location, panic_payload_message,
    record_panic_report,
};
use crate::sysinfo::SystemInfo;
use std::cell::Cell;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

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

/// 崩溃时由宿主提供的内存转储回调：入参为与报告相同的时间戳，成功时返回转储文件路径。
///
/// 回调自行决定是否开启、写到哪里；`mw-telemetry` 不依赖任何转储实现。
pub type DumpHook = Arc<dyn Fn(u64) -> Option<PathBuf> + Send + Sync>;

/// 宿主共享的诊断会话，管理滚动日志、元数据与 panic 报告写入。
pub struct DiagSession {
    filter: LogFilter,
    log: Mutex<Option<RollingFileLog>>,
    crash_dir: PathBuf,
    crash_log_limit: usize,
    meta: Mutex<CrashMeta>,
    hub: Mutex<Option<Telemetry>>,
    dump: Mutex<Option<DumpHook>>,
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
            dump: Mutex::new(None),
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

    /// 注册崩溃内存转储回调；转储文件名会写进同一份崩溃报告的 `memory_dump` 行。
    pub fn set_dump_hook(&self, hook: DumpHook) {
        *lock_unpoison(&self.dump) = Some(hook);
    }

    /// 更新是否设置了显式世界种子（仅布尔值）。
    pub fn set_has_seed(&self, has_seed: bool) {
        lock_unpoison(&self.meta).has_seed = has_seed;
    }

    /// 更新已挂载模块名列表。
    pub fn set_modules(&self, modules: Vec<String>) {
        lock_unpoison(&self.meta).modules = modules;
    }

    /// 写入或更新一项会话信息（世界配置摘要等），随崩溃报告输出；不得放种子明文。
    pub fn set_extra(&self, key: &str, value: &str) {
        let mut meta = lock_unpoison(&self.meta);
        match meta.extra.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = value.into(),
            None => meta.extra.push((key.into(), value.into())),
        }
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
        let mut meta = lock_unpoison(&self.meta).clone();
        let stamp = default_crash_stamp();
        let hook = lock_unpoison(&self.dump).clone();
        let dump = hook.and_then(|hook| hook(stamp));
        if let Some(name) = dump.as_deref().and_then(Path::file_name) {
            meta.extra
                .push(("memory_dump".into(), name.to_string_lossy().into_owned()));
        }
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
        record_panic_report(&self.crash_dir, stamp, &meta, Some(&sys), info, &logs)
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
