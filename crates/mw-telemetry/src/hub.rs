//! 汇总所有遥测状态的中枢。可廉价克隆，线程间共享。

use crate::logs::{Level, LogEntry, LogRing};
use crate::stats::FrameStats;
use crate::sysinfo::{GpuInfo, SystemInfo};
use crate::threads::ThreadSampler;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// 一帧的记录。`spans` 是该帧内各分段的累计耗时（微秒）。
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub index: u64,
    /// 帧起点距启动的毫秒数。
    pub t_ms: u64,
    pub dt_us: u64,
    pub spans: Vec<(&'static str, u64)>,
}

#[derive(Clone, Debug, Default)]
pub struct SpanTotal {
    pub count: u64,
    pub total_us: u64,
    pub max_us: u64,
}

pub(crate) struct Inner {
    pub frames: VecDeque<Frame>,
    pub cap: usize,
    pub frame_count: u64,
    pub cur: Frame,
    pub last: Option<Instant>,
    pub spans: BTreeMap<&'static str, SpanTotal>,
    pub gauges: BTreeMap<String, f64>,
    pub counters: BTreeMap<String, i64>,
    pub logs: LogRing,
    pub system: SystemInfo,
}

#[derive(Clone)]
pub struct Telemetry {
    pub(crate) start: Instant,
    pub(crate) inner: Arc<Mutex<Inner>>,
    pub(crate) threads: Arc<Mutex<ThreadSampler>>,
    pub(crate) hotspots: crate::hotspot::Hotspots,
}

/// 离开作用域时把耗时记入当前帧。
pub struct SpanGuard<'a> {
    hub: &'a Telemetry,
    name: &'static str,
    at: Instant,
}

impl Drop for SpanGuard<'_> {
    fn drop(&mut self) {
        self.hub
            .add_span(self.name, self.at.elapsed().as_micros() as u64);
    }
}

impl Telemetry {
    /// `frame_cap` 为保留的最近帧数，`log_cap` 为保留的日志条数。
    pub fn new(frame_cap: usize, log_cap: usize) -> Self {
        let inner = Inner {
            frames: VecDeque::new(),
            cap: frame_cap.max(16),
            frame_count: 0,
            cur: Frame::default(),
            last: None,
            spans: BTreeMap::new(),
            gauges: BTreeMap::new(),
            counters: BTreeMap::new(),
            logs: LogRing::new(log_cap),
            system: SystemInfo::collect(),
        };
        Self {
            start: Instant::now(),
            inner: Arc::new(Mutex::new(inner)),
            threads: Arc::default(),
            hotspots: crate::hotspot::Hotspots::new(),
        }
    }

    /// tick 热点检测器，默认关闭。
    pub fn hotspots(&self) -> &crate::hotspot::Hotspots {
        &self.hotspots
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn uptime_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// 直接记入一帧已知耗时的数据，不读时钟。用于回放录制数据和确定性测试。
    pub fn record_frame(&self, dt_us: u64, spans: &[(&'static str, u64)]) {
        let t_ms = self.uptime_ms();
        let mut g = self.lock();
        g.frame_count += 1;
        let done = Frame {
            index: g.frame_count,
            t_ms,
            dt_us,
            spans: spans.to_vec(),
        };
        if g.frames.len() == g.cap {
            g.frames.pop_front();
        }
        g.frames.push_back(done);
        for &(name, us) in spans {
            let t = g.spans.entry(name).or_default();
            t.count += 1;
            t.total_us += us;
            t.max_us = t.max_us.max(us);
        }
    }

    /// 每帧开头调用一次：封存上一帧，开始新一帧。
    pub fn frame(&self) {
        let now = Instant::now();
        let t_ms = self.uptime_ms();
        let mut g = self.lock();
        if let Some(prev) = g.last {
            let mut done = std::mem::take(&mut g.cur);
            done.dt_us = (now - prev).as_micros() as u64;
            if g.frames.len() == g.cap {
                g.frames.pop_front();
            }
            g.frames.push_back(done);
        }
        g.last = Some(now);
        g.frame_count += 1;
        g.cur = Frame {
            index: g.frame_count,
            t_ms,
            ..Frame::default()
        };
    }

    pub fn span(&self, name: &'static str) -> SpanGuard<'_> {
        SpanGuard {
            hub: self,
            name,
            at: Instant::now(),
        }
    }

    pub fn add_span(&self, name: &'static str, us: u64) {
        let mut g = self.lock();
        match g.cur.spans.iter_mut().find(|(n, _)| *n == name) {
            Some(s) => s.1 += us,
            None => g.cur.spans.push((name, us)),
        }
        let t = g.spans.entry(name).or_default();
        t.count += 1;
        t.total_us += us;
        t.max_us = t.max_us.max(us);
    }

    pub fn gauge(&self, name: &str, value: f64) {
        self.lock().gauges.insert(name.into(), value);
    }

    pub fn count(&self, name: &str, delta: i64) {
        *self.lock().counters.entry(name.into()).or_default() += delta;
    }

    pub fn log(&self, level: Level, target: &str, message: &str) {
        let t = self.uptime_ms();
        self.lock().logs.push(t, level, target, message);
    }

    pub fn set_gpu(&self, gpu: GpuInfo) {
        self.lock().system.gpu = Some(gpu);
    }

    pub fn set_extra(&self, key: &str, value: &str) {
        let mut g = self.lock();
        g.system.extra.retain(|(k, _)| k != key);
        g.system.extra.push((key.into(), value.into()));
    }

    /// 重新采样各线程 CPU 占用，返回 JSON。探针每秒调用一次。
    pub fn sample_threads(&self) {
        self.threads
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sample();
    }

    /// 最近一次采样的各线程 CPU 占用，高到低。
    pub fn threads(&self) -> Vec<crate::threads::ThreadCpu> {
        self.threads
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .latest
            .clone()
    }

    pub fn gauge_value(&self, name: &str) -> Option<f64> {
        self.lock().gauges.get(name).copied()
    }

    pub fn threads_json(&self) -> serde_json::Value {
        self.threads
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .to_json()
    }

    pub fn system(&self) -> SystemInfo {
        self.lock().system.clone()
    }

    /// 最近 `last` 帧（0 表示全部）的微秒序列。
    pub fn recent_dt(&self, last: usize) -> Vec<u64> {
        let g = self.lock();
        let skip = if last == 0 {
            0
        } else {
            g.frames.len().saturating_sub(last)
        };
        g.frames.iter().skip(skip).map(|f| f.dt_us).collect()
    }

    pub fn recent_frames(&self, last: usize) -> Vec<Frame> {
        let g = self.lock();
        let skip = g.frames.len().saturating_sub(last);
        g.frames.iter().skip(skip).cloned().collect()
    }

    pub fn stats(&self, last: usize) -> FrameStats {
        FrameStats::from_micros(&self.recent_dt(last))
    }

    /// 最近 `limit` 条日志，按序号从旧到新排列。
    pub fn recent_logs(&self, limit: usize) -> Vec<LogEntry> {
        self.lock().logs.query(0, Level::Trace, None, limit)
    }
}
