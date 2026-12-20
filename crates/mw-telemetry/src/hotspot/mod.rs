//! tick 热点检测：按系统、区域、站点累计每拍耗时与工作量，找出最拖慢的区域和机器。
//!
//! 默认关闭，关闭时宿主每拍只读一次原子开关，不读时钟、不分配。开启后系统级每拍计时，
//! 区域与站点级每 `sample_every` 拍抽样一次。本模块不依赖任何项目模块，
//! 坐标以普通整数传入，由宿主（如 `mw-runtime`）负责埋点。耗时只用于诊断，
//! 不得回写模拟状态。

mod report;
mod table;

pub use table::{Batch, RegionKey, SitePos, Stat};

pub use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use table::Table;

/// 默认抽样间隔：每 16 拍做一次区域与站点级计时。
pub const DEFAULT_SAMPLE_EVERY: u32 = 16;
/// 最多保留的站点条数（超过两倍时裁到此数，保留累计最高者）。
pub const SITE_CAP: usize = 4096;

struct Inner {
    enabled: AtomicBool,
    sample_every: AtomicU32,
    ticks: AtomicU64,
    table: Mutex<Table>,
}

/// 热点检测器句柄，可廉价克隆，线程间共享。
#[derive(Clone)]
pub struct Hotspots(Arc<Inner>);

impl Default for Hotspots {
    fn default() -> Self {
        Self::new()
    }
}

impl Hotspots {
    /// 新建，默认关闭。
    pub fn new() -> Self {
        Self(Arc::new(Inner {
            enabled: AtomicBool::new(false),
            sample_every: AtomicU32::new(DEFAULT_SAMPLE_EVERY),
            ticks: AtomicU64::new(0),
            table: Mutex::new(Table::default()),
        }))
    }

    fn table(&self) -> MutexGuard<'_, Table> {
        self.0.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 打开或关闭检测。
    pub fn set_enabled(&self, on: bool) {
        self.0.enabled.store(on, Ordering::Relaxed);
    }

    /// 当前是否开启。
    pub fn enabled(&self) -> bool {
        self.0.enabled.load(Ordering::Relaxed)
    }

    /// 设置区域与站点级抽样间隔（拍数，至少 1，即每拍都计）。
    pub fn set_sample_every(&self, n: u32) {
        self.0.sample_every.store(n.max(1), Ordering::Relaxed);
    }

    /// 当前抽样间隔。
    pub fn sample_every(&self) -> u32 {
        self.0.sample_every.load(Ordering::Relaxed)
    }

    /// 宿主每个调度时刻调用一次。返回本拍是否需要做区域与站点级计时。关闭时恒为假。
    pub fn begin_tick(&self) -> bool {
        if !self.enabled() {
            return false;
        }
        let n = self.0.ticks.fetch_add(1, Ordering::Relaxed);
        let detail = n % u64::from(self.sample_every()) == 0;
        let mut t = self.table();
        t.ticks += 1;
        t.sampled_ticks += u64::from(detail);
        detail
    }

    /// 记一个系统一次推进的耗时（纳秒）与自报工作量。
    pub fn system(&self, name: &'static str, ns: u64, work: u64) {
        self.table().systems.entry(name).or_default().add(ns, work);
    }

    /// 提交一个线程本地批次。每个区域任务结束时调用一次。
    pub fn flush(&self, batch: Batch) {
        self.table().absorb(batch, SITE_CAP);
    }

    /// 清空累计数据，保留开关与抽样设置。
    pub fn reset(&self) {
        *self.table() = Table::default();
        self.0.ticks.store(0, Ordering::Relaxed);
    }

    /// 输出前 `top` 名的热点报告。
    pub fn report(&self, top: usize) -> Value {
        report::build(&self.table(), top, self.enabled(), self.sample_every())
    }
}

#[cfg(test)]
mod tests;
