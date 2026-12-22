//! GPU 帧耗时：在命令缓冲头尾各写一个时间戳，三份回读缓冲轮换，不阻塞主线程。
//! 显卡支持在通道内写时间戳时，每画完一段另写一个，按 [`Part`] 归类。
//! 结果晚两三帧可用。显卡或驱动不支持时 [`GpuTimer::new`] 返回 `None`。

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

const SLOTS: usize = 3;
/// 一帧最多写几个时间戳，含帧头和帧尾。
const STAMPS: u32 = 32;
const STAMP_BYTES: u64 = 8;

/// 时间戳记在哪一项上：从上一个时间戳到这一个，算这一项的耗时。
/// 同一项一帧里可以写几次，耗时相加；没画的项不写，记为 0。
/// 新通道在这里和 [`GpuParts`] 各加一项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Shadow,
    Opaque,
    Light,
    Sky,
    Translucent,
    Shafts,
    Post,
}

/// 一帧里各通道的显卡耗时（毫秒）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuParts {
    /// 阴影图。没有区块或基础档时接近 0。
    pub shadow: f32,
    /// 清屏、场景物体和不透明区块。
    pub opaque: f32,
    /// 最高档的全屏打光，含打光之前的附加通道。
    pub light: f32,
    /// 天空与云，含三分之一分辨率的云图。
    pub sky: f32,
    /// 水等半透明区块。
    pub translucent: f32,
    /// 高档的半分辨率光柱。
    pub shafts: f32,
    /// 超分、泛光、曝光和铺到窗口。
    pub post: f32,
}

impl GpuParts {
    fn slot(&mut self, part: Part) -> &mut f32 {
        match part {
            Part::Shadow => &mut self.shadow,
            Part::Opaque => &mut self.opaque,
            Part::Light => &mut self.light,
            Part::Sky => &mut self.sky,
            Part::Translucent => &mut self.translucent,
            Part::Shafts => &mut self.shafts,
            Part::Post => &mut self.post,
        }
    }

    /// `ms[i]` 是第 i 段的耗时，`marks[i]` 说明它属于哪一项。
    fn sum(marks: &[Part], ms: impl Fn(usize) -> f32) -> Self {
        let mut parts = Self::default();
        for (i, &part) in marks.iter().enumerate() {
            *parts.slot(part) += ms(i);
        }
        parts
    }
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
    /// 各槽那一帧写过的分段，按先后。
    marks: [Vec<Part>; SLOTS],
    /// 这一帧到目前为止写过的分段。
    writing: RefCell<Vec<Part>>,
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
                    size: u64::from(STAMPS) * STAMP_BYTES,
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
                marks: Default::default(),
                writing: RefCell::default(),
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
        self.writing.borrow_mut().clear();
        encoder.write_timestamp(&self.set, 0);
    }

    /// 登记一段，返回它的时间戳编号；设备不支持分段或已经写满时为 `None`。
    fn next_stamp(&self, part: Part) -> Option<u32> {
        let mut writing = self.writing.borrow_mut();
        // 0 号是帧头，最后留一个给帧尾。
        let stamp = writing.len() as u32 + 1;
        if !self.parts || stamp >= STAMPS - 1 {
            return None;
        }
        writing.push(part);
        Some(stamp)
    }

    /// 在通道之外写分段时间戳：到这里为止算 `part` 的。
    pub fn mark(&self, encoder: &mut CommandEncoder, part: Part) {
        if let Some(stamp) = self.next_stamp(part) {
            encoder.write_timestamp(&self.set, stamp);
        }
    }

    /// 在渲染通道内写分段时间戳。
    pub fn mark_pass(&self, pass: &mut RenderPass<'_>, part: Part) {
        if let Some(stamp) = self.next_stamp(part) {
            pass.write_timestamp(&self.set, stamp);
        }
    }

    /// 写结束时间戳并把结果复制到当前回读槽；槽还没取走时跳过这一帧。
    pub fn end(&mut self, encoder: &mut CommandEncoder) {
        let last = self.writing.borrow().len() as u32 + 1;
        encoder.write_timestamp(&self.set, last);
        if self.asked[self.next] {
            return;
        }
        self.marks[self.next] = self.writing.take();
        // 没写过的查询不能解析，只取写过的。
        let bytes = u64::from(last + 1) * STAMP_BYTES;
        encoder.resolve_query_set(&self.set, 0..last + 1, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read[self.next], 0, bytes);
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
            let marks = &self.marks[slot];
            let total = ms(0, marks.len() + 1);
            let parts = self.parts.then(|| GpuParts::sum(marks, |i| ms(i, i + 1)));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_parts_add_up_and_missing_ones_stay_zero() {
        let marks = [Part::Shadow, Part::Sky, Part::Opaque, Part::Sky];
        let parts = GpuParts::sum(&marks, |i| [1., 2., 4., 8.][i]);
        let want = GpuParts {
            shadow: 1.,
            opaque: 4.,
            sky: 10.,
            ..Default::default()
        };
        assert_eq!(parts, want);
    }
}
