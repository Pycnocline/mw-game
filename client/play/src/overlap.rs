//! 本地模拟独占可写世界。调用线程只能展示此前完整提交的快照。

use crate::{FrameOutput, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_runtime::SimPool;
use std::time::{Duration, Instant};

/// 单次快照交接的实测墙钟。两个阶段可以重叠，不能把它们相加作为端到端耗时。
#[derive(Clone, Copy, Debug)]
pub struct FrameTiming {
    /// 模拟实际执行时间，含子阶段屏障。
    pub simulation: Duration,
    /// 调用线程消费上一份快照花费的时间。
    pub presentation: Duration,
    /// 展示结束后等待模拟池的时间，串行退化时为模拟耗时。
    pub wait: Duration,
    /// 是否已投递到模拟池。实际重叠量取决于两边的工作量。
    pub overlapped: bool,
}

fn measure<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    (f(), start.elapsed())
}

impl VoxelGame {
    fn frame_pool(&self) -> Option<&SimPool> {
        #[cfg(feature = "factory")]
        if self.remote_life.is_none() && self.remote_edits.is_none() {
            return self.industry_pool.as_ref();
        }
        None
    }

    /// 本机是否可以复用模拟池，让上一帧的只读展示与下一步计算同时进行。
    pub fn can_overlap(&self) -> bool {
        self.frame_pool().is_some()
    }

    /// 与 [Self::frame] 使用相同输入和游戏时钟。展示函数在调用线程执行一次。
    /// 返回时本帧已经完整结算，可继续读写世界、切换维度或保存。
    pub fn frame_overlapped<R>(
        &mut self,
        input: &FrameInput,
        dt: f32,
        present: impl FnOnce() -> R,
    ) -> (FrameOutput, R, FrameTiming) {
        self.advance_with_snapshot(input, dt, None, present)
    }

    /// 同 [Self::frame_overlapped]，将玩家背包与世界一起独占借给本次推进。
    pub fn frame_with_overlapped<R>(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: &mut Survival<'_>,
        present: impl FnOnce() -> R,
    ) -> (FrameOutput, R, FrameTiming) {
        self.advance_with_snapshot(input, dt, Some(survival), present)
    }

    fn advance_with_snapshot<R>(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: Option<&mut Survival<'_>>,
        present: impl FnOnce() -> R,
    ) -> (FrameOutput, R, FrameTiming) {
        let pool = self.frame_pool().filter(|_| dt > 0.).cloned();
        let advance = || {
            measure(|| match survival {
                None => self.frame(input, dt),
                Some(s) => self.frame_with(input, dt, s),
            })
        };
        let ((out, simulation), (result, presentation), wait) = match &pool {
            Some(pool) => {
                let (scene, (display, done)) = pool.overlap(advance, || {
                    let display = measure(present);
                    (display, Instant::now())
                });
                (scene, display, done.elapsed())
            }
            None => {
                let display = measure(present);
                let scene = advance();
                let wait = scene.1;
                (scene, display, wait)
            }
        };
        (
            out,
            result,
            FrameTiming {
                simulation,
                presentation,
                wait,
                overlapped: pool.is_some(),
            },
        )
    }
}
