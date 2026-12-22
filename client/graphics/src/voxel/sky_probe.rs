//! 上一两帧画面里有没有露出天空：画天空时套一个遮挡查询，结果晚几帧读回，不阻塞。
//! 连着几帧一个像素都没露出时，云图改画粗的；仍然照画，刚看见天时不会缺云。
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use wgpu::*;

const SLOTS: usize = 3;
/// 连续这么多个结果都是零才算看不到天。
const HOLD: u32 = 4;
const BYTES: u64 = 8;

/// 连续多少个结果没看到天。
#[derive(Default)]
struct Streak(u32);

impl Streak {
    /// 记一个结果（通过深度测试的采样数），返回现在是否算看不到天。
    fn push(&mut self, samples: u64) -> bool {
        self.0 = if samples == 0 {
            self.0.saturating_add(1)
        } else {
            0
        };
        self.hidden()
    }

    fn hidden(&self) -> bool {
        self.0 >= HOLD
    }
}

struct Slot {
    read: Buffer,
    /// 本帧刚把结果复制进来，还没请求映射。
    copied: AtomicBool,
    /// 映射请求已发出，尚未取走。
    asked: bool,
    ready: Arc<AtomicBool>,
}

pub(super) struct SkyProbe {
    set: QuerySet,
    resolve: Buffer,
    slots: [Slot; SLOTS],
    next: AtomicUsize,
    streak: Streak,
    /// 这一帧要不要套查询。
    armed: AtomicBool,
    /// 这一帧真的画了查询。
    drawn: AtomicBool,
}

impl SkyProbe {
    pub fn new(device: &Device) -> Self {
        let buffer = |label, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: device.create_query_set(&QuerySetDescriptor {
                label: Some("sky probe"),
                ty: QueryType::Occlusion,
                count: 1,
            }),
            resolve: buffer(
                "sky probe resolve",
                BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            ),
            slots: std::array::from_fn(|_| Slot {
                read: buffer(
                    "sky probe read",
                    BufferUsages::MAP_READ | BufferUsages::COPY_DST,
                ),
                copied: AtomicBool::new(false),
                asked: false,
                ready: Default::default(),
            }),
            next: AtomicUsize::new(0),
            streak: Streak::default(),
            armed: AtomicBool::new(false),
            drawn: AtomicBool::new(false),
        }
    }

    /// 这一帧不查询。
    pub fn disarm(&self) {
        self.armed.store(false, Ordering::Relaxed);
    }

    /// 帧开头调用，上一帧须已提交（或整帧丢弃）。取走到了的结果，返回是否看不到天。
    pub fn begin_frame(&mut self, device: &Device) -> bool {
        for slot in &mut self.slots {
            if slot.copied.swap(false, Ordering::Relaxed) {
                let flag = slot.ready.clone();
                slot.read.slice(..).map_async(MapMode::Read, move |r| {
                    flag.store(r.is_ok(), Ordering::Release);
                });
                slot.asked = true;
            }
        }
        let _ = device.poll(PollType::Poll);
        // 从最早写的槽开始取，保持先后顺序。
        for i in 0..SLOTS {
            let slot = &mut self.slots[(*self.next.get_mut() + i) % SLOTS];
            if !slot.ready.swap(false, Ordering::Acquire) {
                continue;
            }
            let view = slot.read.slice(..).get_mapped_range();
            let samples = u64::from_le_bytes(view[..8].try_into().unwrap());
            drop(view);
            slot.read.unmap();
            slot.asked = false;
            self.streak.push(samples);
        }
        self.armed.store(true, Ordering::Relaxed);
        self.streak.hidden()
    }

    /// 本帧的渲染通道要带上的查询集。
    pub fn set(&self) -> Option<&QuerySet> {
        self.armed.load(Ordering::Relaxed).then_some(&self.set)
    }

    /// 在带着 [`Self::set`] 的通道里画天空。
    pub fn around(&self, pass: &mut RenderPass<'_>, draw: impl FnOnce(&mut RenderPass<'_>)) {
        let armed = self.armed.load(Ordering::Relaxed);
        if armed {
            pass.begin_occlusion_query(0);
        }
        draw(pass);
        if armed {
            pass.end_occlusion_query();
            self.drawn.store(true, Ordering::Relaxed);
        }
    }

    /// 通道结束后把结果复制出来；槽还没取走时跳过这一帧。
    pub fn resolve(&self, encoder: &mut CommandEncoder) {
        if !self.drawn.swap(false, Ordering::Relaxed) {
            return;
        }
        let next = self.next.load(Ordering::Relaxed);
        let slot = &self.slots[next];
        if slot.asked || slot.copied.load(Ordering::Relaxed) {
            return;
        }
        encoder.resolve_query_set(&self.set, 0..1, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &slot.read, 0, BYTES);
        slot.copied.store(true, Ordering::Relaxed);
        self.next.store((next + 1) % SLOTS, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_needs_several_empty_results_and_ends_at_once() {
        let mut s = Streak::default();
        for _ in 1..HOLD {
            assert!(!s.push(0));
        }
        assert!(s.push(0));
        assert!(!s.push(1));
        assert!(!s.push(0));
    }
}
