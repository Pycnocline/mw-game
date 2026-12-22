//! 显卡计时：一帧里每个绘制步骤用了多久，画了多少顶点、三角形和像素。
//!
//! 用法是“打点”：每做完一步写一句 `mark(encoder, "名字")`，从上一个点到这个点的时间就记在这个名字下。
//! 新增步骤不用改这里。帧头由 [`GpuTimer::begin`] 写，最后一步由 [`GpuTimer::end`] 写。
//!
//! 三份回读缓冲轮换，不阻塞主线程，结果晚两三帧可用。显卡或驱动不支持时间戳时
//! [`GpuTimer::new`] 返回 `None`；不支持在通道内写时间戳时只有整帧耗时。
//!
//! 数量统计（[`PassCounts`]）默认关，只在分析时打开：它会拖慢画面，不能和耗时一起测。

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

mod parts;
#[cfg(test)]
mod tests;
mod timeline;

pub use parts::{PassCounts, PassTime};

const SLOTS: usize = 3;
/// 一帧最多多少个时间戳，含帧头。超出的步骤并进最后一步。
const STAMPS: u32 = 48;
/// 一帧最多多少段数量统计；一个步骤可以有好几段，例如分几个通道画的阴影。
const COUNTERS: u32 = 48;
const STAMP_BYTES: u64 = STAMPS as u64 * 8;
/// 解析查询的目标偏移必须按 256 对齐。
const COUNT_AT: u64 = STAMP_BYTES.next_multiple_of(QUERY_RESOLVE_BUFFER_ALIGNMENT);
const BYTES: u64 = COUNT_AT + COUNTERS as u64 * COUNT_BYTES;
const COUNT_BYTES: u64 = 3 * 8;

pub const FEATURES: Features =
    Features::TIMESTAMP_QUERY.union(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

/// 一帧里打过的点。`names[i]` 是第 `i + 1` 个时间戳之前那一步。
#[derive(Clone, Default)]
struct Log {
    names: Vec<&'static str>,
    /// 每段数量统计属于第几步。
    counted: Vec<usize>,
    /// 有一段统计还没结束。
    open: bool,
    /// 提交前的时刻，录制用的时间；没在录制时为 0。
    sent: u64,
}

pub struct GpuTimer {
    stamps: QuerySet,
    counters: Option<QuerySet>,
    counting: bool,
    resolve: Buffer,
    read: [Buffer; SLOTS],
    /// 该槽的映射请求已发出，尚未取走。
    asked: [bool; SLOTS],
    ready: [Arc<AtomicBool>; SLOTS],
    logs: [Log; SLOTS],
    next: usize,
    period_ns: f32,
    /// 设备支持在渲染通道内写时间戳。
    parts: bool,
    /// 录制通道时只借得到共享引用，所以放在单元格里。
    log: RefCell<Log>,
    last: Option<Reading>,
    laps: RefCell<timeline::Laps>,
    timeline: timeline::Timeline,
}

/// 一帧的结果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading {
    pub total_ms: f32,
    /// 按绘制顺序；同名步骤已合并。不支持分段时为空。
    pub passes: Vec<PassTime>,
}

impl GpuTimer {
    pub fn new(device: &Device, queue: &Queue, backend: Backend) -> Option<Self> {
        let has = |f| device.features().contains(f);
        has(FEATURES).then(|| {
            let buffer = |label, usage| {
                device.create_buffer(&BufferDescriptor {
                    label: Some(label),
                    size: BYTES,
                    usage,
                    mapped_at_creation: false,
                })
            };
            let read = || {
                buffer(
                    "gpu-timer-read",
                    BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                )
            };
            let set = |label, ty, count| {
                device.create_query_set(&QuerySetDescriptor {
                    label: Some(label),
                    ty,
                    count,
                })
            };
            // DX12 不管要哪几项都写回全部 11 项，图形库按要的项数算步长，读出来会错位。
            let countable = backend != Backend::Dx12 && has(Features::PIPELINE_STATISTICS_QUERY);
            Self {
                stamps: set("gpu-timer", QueryType::Timestamp, STAMPS),
                counters: countable.then(|| {
                    let types = PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
                        | PipelineStatisticsTypes::CLIPPER_PRIMITIVES_OUT
                        | PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS;
                    let ty = QueryType::PipelineStatistics(types);
                    set("gpu-counters", ty, COUNTERS)
                }),
                counting: false,
                resolve: buffer(
                    "gpu-timer-resolve",
                    BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                ),
                read: [read(), read(), read()],
                asked: [false; SLOTS],
                ready: Default::default(),
                logs: Default::default(),
                next: 0,
                period_ns: queue.get_timestamp_period(),
                parts: has(Features::TIMESTAMP_QUERY_INSIDE_PASSES),
                log: RefCell::default(),
                last: None,
                laps: RefCell::default(),
                timeline: Default::default(),
            }
        })
    }

    /// 最近取回的一帧。
    pub fn last(&self) -> Option<&Reading> {
        self.last.as_ref()
    }

    /// 开关数量统计，返回现在是否在统计。
    pub fn set_counting(&mut self, on: bool) -> bool {
        self.counting = on && self.parts && self.counters.is_some();
        self.counting
    }

    pub fn begin(&self, encoder: &mut CommandEncoder) {
        *self.log.borrow_mut() = Log::default();
        self.laps.borrow_mut().start();
        encoder.write_timestamp(&self.stamps, 0);
    }

    /// 记下刚做完的一步，取得它的时间戳编号。留一个给 [`Self::end`]。
    fn step(&self, name: &'static str) -> Option<u32> {
        self.laps.borrow_mut().lap(name);
        let mut log = self.log.borrow_mut();
        debug_assert!(!log.open, "先结束数量统计再打点");
        if !self.parts || log.names.len() as u32 + 2 >= STAMPS {
            return None;
        }
        log.names.push(name);
        Some(log.names.len() as u32)
    }

    /// 在通道之外打点：上一个点以来的耗时归 `name`。
    pub fn mark(&self, encoder: &mut CommandEncoder, name: &'static str) {
        if let Some(i) = self.step(name) {
            encoder.write_timestamp(&self.stamps, i);
        }
    }

    /// 在渲染通道内打点。正在统计数量时先结束这一段。
    pub fn mark_pass(&self, pass: &mut RenderPass<'_>, name: &'static str) {
        self.close(pass);
        if let Some(i) = self.step(name) {
            pass.write_timestamp(&self.stamps, i);
        }
    }

    /// 从这里开始统计数量，归给下一个打点的步骤。没打开统计时什么也不做。
    pub fn open(&self, pass: &mut RenderPass<'_>) {
        let mut log = self.log.borrow_mut();
        let Some(set) = self.counters.as_ref().filter(|_| self.counting) else {
            return;
        };
        if log.open || log.counted.len() as u32 >= COUNTERS {
            return;
        }
        pass.begin_pipeline_statistics_query(set, log.counted.len() as u32);
        let step = log.names.len();
        log.counted.push(step);
        log.open = true;
    }

    /// 结束一段数量统计。通道结束前必须调用；没开过时什么也不做。
    pub fn close(&self, pass: &mut RenderPass<'_>) {
        let mut log = self.log.borrow_mut();
        if std::mem::take(&mut log.open) {
            pass.end_pipeline_statistics_query();
        }
    }

    /// 写结束时间戳（最后一步叫 `name`）并把结果复制到当前回读槽；槽还没取走时跳过这一帧。
    pub fn end(&mut self, encoder: &mut CommandEncoder, name: &'static str) {
        let log = self.log.get_mut();
        log.names.push(name);
        if mw_trace::recording() {
            log.sent = mw_trace::now_ns();
        }
        let stamps = log.names.len() as u32 + 1;
        encoder.write_timestamp(&self.stamps, stamps - 1);
        if self.asked[self.next] {
            return;
        }
        // 没写过的查询不能解析，所以只解析写过的那几个。
        encoder.resolve_query_set(&self.stamps, 0..stamps, &self.resolve, 0);
        let counted = log.counted.len() as u32;
        if let Some(set) = self.counters.as_ref().filter(|_| counted > 0) {
            encoder.resolve_query_set(set, 0..counted, &self.resolve, COUNT_AT);
        }
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read[self.next], 0, BYTES);
        self.logs[self.next] = std::mem::take(log);
    }

    /// 提交之后调用：为刚写入的槽请求映射，并取走已完成的槽。
    pub fn collect(&mut self, device: &Device, wrote: bool) {
        if wrote && !self.asked[self.next] {
            let (slot, flag) = (self.next, self.ready[self.next].clone());
            self.read[slot]
                .slice(..)
                .map_async(MapMode::Read, move |r| {
                    flag.store(r.is_ok(), Ordering::Release);
                });
            self.asked[slot] = true;
            self.next = (self.next + 1) % SLOTS;
        }
        let _ = device.poll(PollType::Poll);
        // 从最旧的槽取起，`last` 留下最新的一帧。
        for slot in (0..SLOTS).map(|i| (self.next + i) % SLOTS) {
            if !self.ready[slot].swap(false, Ordering::Acquire) {
                continue;
            }
            let view = self.read[slot].slice(..).get_mapped_range();
            let words: Vec<u64> = view
                .chunks_exact(8)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap_or_default()))
                .collect();
            drop(view);
            self.read[slot].unmap();
            self.asked[slot] = false;
            let (stamps, counts) = words.split_at(COUNT_AT as usize / 8);
            let log = std::mem::take(&mut self.logs[slot]);
            if self.parts {
                self.timeline
                    .gpu(&log.names, stamps, self.period_ns, log.sent);
            }
            self.last = Some(parts::read(
                &log.names,
                &log.counted,
                stamps,
                counts,
                self.period_ns,
                self.parts,
            ));
        }
    }

    /// 本帧是否会写入回读槽（供调用方决定是否 `collect(.., true)`）。
    pub fn will_write(&self) -> bool {
        !self.asked[self.next]
    }
}
