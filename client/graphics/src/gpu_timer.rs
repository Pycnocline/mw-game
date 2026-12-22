//! GPU 帧耗时：在命令缓冲头尾各写一个时间戳，三份回读缓冲轮换，不阻塞主线程。
//! 显卡支持在通道内写时间戳时，另在阴影、云图、不透明、天空、半透明、光柱、后处理之后各写一个。
//! 结果晚两三帧可用。显卡或驱动不支持时 [`GpuTimer::new`] 返回 `None`。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

const SLOTS: usize = 3;
const STAMPS: u32 = 9;
const BYTES: u64 = STAMPS as u64 * 8;

/// 分段时间戳的编号。0 是帧头，1 是帧尾。调用方要按顺序全部写到。
pub const SHADOW_END: u32 = 2;
pub const OPAQUE_END: u32 = 3;
pub const SKY_END: u32 = 4;
pub const TRANSLUCENT_END: u32 = 5;
pub const SHAFTS_END: u32 = 6;
/// 超分和后处理之后。
pub const POST_END: u32 = 7;
/// 云图之后，在阴影与主通道之间。
pub const CLOUDS_END: u32 = 8;

/// 一帧里各通道的显卡耗时（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuParts {
    /// 阴影图。没有区块或基础档时接近 0。
    pub shadow: f32,
    /// 清屏、场景物体和不透明区块。
    pub opaque: f32,
    /// 天空与云，含三分之一分辨率的云图。
    pub sky: f32,
    /// 水等半透明区块。
    pub translucent: f32,
    /// 高档的半分辨率光柱。
    pub shafts: f32,
    /// 超分、泛光、曝光和铺到窗口。
    pub post: f32,
}

pub const FEATURES: Features =
    Features::TIMESTAMP_QUERY.union(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);

pub struct GpuTimer {
    set: QuerySet,
    resolve: Buffer,
    read: [Buffer; SLOTS],
    /// 该槽的映射请求已发出，尚未取走。
    asked: [bool; SLOTS],
    ready: [Arc<AtomicBool>; SLOTS],
    next: usize,
    period_ns: f32,
    pub last_ms: Option<f32>,
    /// 设备支持在渲染通道内写时间戳。
    parts: bool,
    pub last_parts: Option<GpuParts>,
}

impl GpuTimer {
    pub fn new(device: &Device, queue: &Queue) -> Option<Self> {
        device.features().contains(FEATURES).then(|| {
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
            Self {
                set: device.create_query_set(&QuerySetDescriptor {
                    label: Some("gpu-timer"),
                    ty: QueryType::Timestamp,
                    count: STAMPS,
                }),
                resolve: buffer(
                    "gpu-timer-resolve",
                    BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                ),
                read: [read(), read(), read()],
                asked: [false; SLOTS],
                ready: Default::default(),
                next: 0,
                period_ns: queue.get_timestamp_period(),
                last_ms: None,
                parts: device
                    .features()
                    .contains(Features::TIMESTAMP_QUERY_INSIDE_PASSES),
                last_parts: None,
            }
        })
    }

    pub fn begin(&self, encoder: &mut CommandEncoder) {
        encoder.write_timestamp(&self.set, 0);
    }

    /// 在通道之外写分段时间戳。
    pub fn mark(&self, encoder: &mut CommandEncoder, stamp: u32) {
        if self.parts {
            encoder.write_timestamp(&self.set, stamp);
        }
    }

    /// 本帧没有区块渲染器时，把通道内的时间戳连着写完。
    pub fn mark_empty_pass(&self, pass: &mut RenderPass<'_>) {
        for stamp in OPAQUE_END..=TRANSLUCENT_END {
            self.mark_pass(pass, stamp);
        }
    }

    /// 在渲染通道内写分段时间戳。
    pub fn mark_pass(&self, pass: &mut RenderPass<'_>, stamp: u32) {
        if self.parts {
            pass.write_timestamp(&self.set, stamp);
        }
    }

    /// 写结束时间戳并把结果复制到当前回读槽；槽还没取走时跳过这一帧。
    pub fn end(&mut self, encoder: &mut CommandEncoder) {
        encoder.write_timestamp(&self.set, 1);
        if self.asked[self.next] {
            return;
        }
        // 没写过的查询不能解析。
        let count = if self.parts { STAMPS } else { 2 };
        encoder.resolve_query_set(&self.set, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read[self.next], 0, BYTES);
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
        for slot in 0..SLOTS {
            if !self.ready[slot].swap(false, Ordering::Acquire) {
                continue;
            }
            let view = self.read[slot].slice(..).get_mapped_range();
            let word = |i: usize| u64::from_le_bytes(view[i * 8..i * 8 + 8].try_into().unwrap());
            let ms = |from: usize, to: usize| {
                word(to).saturating_sub(word(from)) as f32 * self.period_ns / 1.0e6
            };
            let total = ms(0, 1);
            let parts = self.parts.then(|| GpuParts {
                shadow: ms(0, SHADOW_END as usize),
                opaque: ms(CLOUDS_END as usize, OPAQUE_END as usize),
                sky: ms(SHADOW_END as usize, CLOUDS_END as usize)
                    + ms(OPAQUE_END as usize, SKY_END as usize),
                translucent: ms(SKY_END as usize, TRANSLUCENT_END as usize),
                shafts: ms(TRANSLUCENT_END as usize, SHAFTS_END as usize),
                post: ms(SHAFTS_END as usize, POST_END as usize),
            });
            drop(view);
            self.read[slot].unmap();
            self.asked[slot] = false;
            self.last_ms = Some(total);
            self.last_parts = parts;
        }
    }

    /// 本帧是否会写入回读槽（供调用方决定是否 `collect(.., true)`）。
    pub fn will_write(&self) -> bool {
        !self.asked[self.next]
    }
}
