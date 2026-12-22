//! 开关、时钟、线程登记和取出。

use crate::capture::{Capture, Kind, Record, Thread};
use crate::log::Log;
use crate::site::{self, Site};
use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

/// 这次编译是否带录制。
pub const AVAILABLE: bool = cfg!(any(test, feature = "record"));

/// 已结束的线程最多留这么多条泳道，线程反复新建时内存不会一直涨。
const MAX_ENDED: usize = 16;

static ON: AtomicBool = AtomicBool::new(false);
static LOGS: Mutex<Vec<Arc<Log>>> = Mutex::new(Vec::new());
static START: OnceLock<Instant> = OnceLock::new();

/// 正在录制。没编译录制时恒为假，调用处会被整个优化掉。
#[inline]
pub fn recording() -> bool {
    AVAILABLE && ON.load(Relaxed)
}

/// 开始或停止录制。停止后已有记录还在。没编译录制时不起作用。
pub fn set_recording(on: bool) {
    now_ns();
    ON.store(on && AVAILABLE, Relaxed);
}

/// 录制用的时间：本进程第一次用到录制之后的纳秒数。
#[inline]
pub fn now_ns() -> u64 {
    let t = START.get_or_init(Instant::now).elapsed();
    t.as_secs() * 1_000_000_000 + u64::from(t.subsec_nanos())
}

fn add_log(name: String) -> Arc<Log> {
    let log = Arc::new(Log::new(name));
    let mut logs = LOGS.lock().unwrap_or_else(PoisonError::into_inner);
    let ended = |l: &Arc<Log>| l.ended.load(Relaxed);
    if logs.iter().filter(|l| ended(l)).count() >= MAX_ENDED {
        if let Some(oldest) = logs.iter().position(ended) {
            logs.remove(oldest);
        }
    }
    logs.push(log.clone());
    log
}

/// 随线程一起结束，好让泳道知道不会再有新记录。
struct Local(Arc<Log>);

impl Drop for Local {
    fn drop(&mut self) {
        self.0.ended.store(true, Relaxed);
    }
}

thread_local! {
    static LOCAL: OnceCell<Local> = const { OnceCell::new() };
}

fn push(record: Record) {
    // 线程正在退出时本地变量可能已经没了，丢掉这一条。
    let _ = LOCAL.try_with(|cell| {
        let local = cell.get_or_init(|| {
            let current = std::thread::current();
            Local(add_log(current.name().unwrap_or("未命名线程").to_owned()))
        });
        local.0.push(record);
    });
}

/// 正在计时的一段，离开作用域时记下。通常由 [`zone!`](crate::zone) 生成。
#[must_use]
pub struct Span(Option<(&'static Site, u64, u64)>);

impl Span {
    /// 开始一段。`arg` 只在录制时才计算。
    #[inline]
    pub fn enter(site: &'static Site, arg: impl FnOnce() -> u64) -> Self {
        Self(recording().then(|| {
            let arg = arg();
            (site, now_ns(), arg)
        }))
    }

    /// 开始一段，名字在运行时才知道。
    #[inline]
    pub fn named(name: &'static str) -> Self {
        Self(recording().then(|| (Site::named(name), now_ns(), 0)))
    }
}

impl Drop for Span {
    #[inline]
    fn drop(&mut self) {
        if let Some((site, start, arg)) = self.0 {
            push(Record {
                start,
                end: now_ns(),
                site: site.id(),
                kind: Kind::Zone,
                arg,
            });
        }
    }
}

/// 补记一段已经量好的时间，用于自己掐表的代码。
#[inline]
pub fn past(name: &'static str, from: Instant, to: Instant) {
    if recording() {
        let zero = *START.get_or_init(Instant::now);
        let ns = |t: Instant| t.saturating_duration_since(zero).as_nanos() as u64;
        push(Record {
            start: ns(from),
            end: ns(to.max(from)),
            site: Site::named(name).id(),
            kind: Kind::Zone,
            arg: 0,
        });
    }
}

/// 记下一个随时间变化的数值。
#[inline]
pub fn plot(site: &'static Site, value: f64) {
    if recording() {
        let now = now_ns();
        push(Record {
            start: now,
            end: now,
            site: site.id(),
            kind: Kind::Plot,
            arg: value.to_bits(),
        });
    }
}

/// 主循环每帧开头调用一次，记下刚过去的一帧，返回它的纳秒数。
/// 第一次调用、刚打开录制或没在录制时返回 `None`。
pub fn frame() -> Option<u64> {
    static SITE: Site = Site::new("帧", "", 0);
    static LAST: AtomicU64 = AtomicU64::new(0);
    static COUNT: AtomicU64 = AtomicU64::new(0);
    if !recording() {
        LAST.store(0, Relaxed);
        return None;
    }
    let end = now_ns();
    let start = LAST.swap(end.max(1), Relaxed);
    if start == 0 {
        return None;
    }
    push(Record {
        start,
        end,
        site: SITE.id(),
        kind: Kind::Frame,
        arg: COUNT.fetch_add(1, Relaxed),
    });
    Some(end.saturating_sub(start))
}

/// 不属于某个线程的泳道，比如显卡。时间由调用方给出。
pub struct Track(OnceCell<Local>, &'static str);

impl Track {
    /// 建立一条泳道，第一次写入时才占内存。
    pub const fn new(name: &'static str) -> Self {
        Self(OnceCell::new(), name)
    }

    /// 补记一段，`start` 与 `end` 用 [`now_ns`] 的时间。
    pub fn push(&mut self, site: &'static Site, start: u64, end: u64) {
        if recording() {
            let local = self.0.get_or_init(|| Local(add_log(self.1.to_owned())));
            local.0.push(Record {
                start,
                end: end.max(start),
                site: site.id(),
                kind: Kind::Zone,
                arg: 0,
            });
        }
    }
}

/// 取出最近的记录。录制可以继续，不会让写的线程等待。
pub fn capture() -> Capture {
    let logs = LOGS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let threads = logs
        .iter()
        .map(|l| Thread {
            name: l.name.clone(),
            records: l.read(),
        })
        .collect();
    Capture {
        meta: Vec::new(),
        // 在记录之后取，记录里的编号才一定都查得到。
        sites: site::all(),
        threads,
    }
}

#[cfg(test)]
mod tests;
