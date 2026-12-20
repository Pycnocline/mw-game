//! GPU 帧耗时：在命令缓冲头尾各写一个时间戳，三份回读缓冲轮换，不阻塞主线程。
//! 结果晚两三帧可用。显卡或驱动不支持时 [`GpuTimer::new`] 返回 `None`。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

const SLOTS: usize = 3;
const BYTES: u64 = 16;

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
                    count: 2,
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
            }
        })
    }

    pub fn begin(&self, encoder: &mut CommandEncoder) {
        encoder.write_timestamp(&self.set, 0);
    }

    /// 写结束时间戳并把结果复制到当前回读槽；槽还没取走时跳过这一帧。
    pub fn end(&mut self, encoder: &mut CommandEncoder) {
        encoder.write_timestamp(&self.set, 1);
        if self.asked[self.next] {
            return;
        }
        encoder.resolve_query_set(&self.set, 0..2, &self.resolve, 0);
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
            let ticks = word(1).saturating_sub(word(0));
            drop(view);
            self.read[slot].unmap();
            self.asked[slot] = false;
            self.last_ms = Some(ticks as f32 * self.period_ns / 1.0e6);
        }
    }

    /// 本帧是否会写入回读槽（供调用方决定是否 `collect(.., true)`）。
    pub fn will_write(&self) -> bool {
        !self.asked[self.next]
    }
}
