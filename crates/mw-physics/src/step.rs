//! 固定物理时间步：有理 `120 Hz` 步长与整数毫秒游戏时钟的精确对齐。
//!
//! 每 `6` 个物理步恰好等于 `6 / 120 = 0.05` 秒 = `50 ms`，与 `mw-runtime` 默认调度步整除无余数。
use mw_motion::Time;

/// 物理求解固定频率（Hz）。
pub const PHYSICS_HZ: u64 = 120;

/// 单个物理步时长（秒），等于 `1 / 120`。
pub const FIXED_DT: f64 = 1.0 / PHYSICS_HZ as f64;

/// 单个 `50 ms` 运行时调度步内包含的物理步数（`6 / 120 s = 50 ms`）。
pub const STEPS_PER_TICK_50MS: u64 = 6;

/// 与 [`STEPS_PER_TICK_50MS`] 精确对齐的整数毫秒时长。
pub const TICK_MS_50: u64 = 50;

/// 基于有理步序号的物理时钟，避免长时运行下的浮点累计漂移。
///
/// 第 `k` 步对应的相对毫秒数为 `k * 1000 / 120 = k * 25 / 3`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepClock {
    origin_ms: u64,
    step_index: u64,
}

impl StepClock {
    /// 从给定的整数毫秒起点初始化物理时钟。
    #[must_use]
    pub const fn new(origin_ms: u64) -> Self {
        Self {
            origin_ms,
            step_index: 0,
        }
    }

    /// 当前已执行的物理步序号。
    #[must_use]
    pub const fn step_index(&self) -> u64 {
        self.step_index
    }

    /// 时钟起点（整数毫秒）。
    #[must_use]
    pub const fn origin_ms(&self) -> u64 {
        self.origin_ms
    }

    /// 相对于起点的精确秒数（`step_index / 120.0`）。
    #[must_use]
    pub fn elapsed_secs(&self) -> f64 {
        self.step_index as f64 / PHYSICS_HZ as f64
    }

    /// 计算给定步序号对应的精确 [`mw_motion::Time`]。
    ///
    /// 使用整数商与余数避免长时累计误差：`6` 的倍数步的 `part` 严格为 `0.0`。
    #[must_use]
    pub fn time_at_step(&self, step: u64) -> Time {
        let num = u128::from(step) * 25;
        let whole_ms = (num / 3) as u64;
        let rem = (num % 3) as f64;
        let ms = self.origin_ms.saturating_add(whole_ms).min(i64::MAX as u64) as i64;
        Time {
            ms,
            part: rem / 3.0,
        }
    }

    /// 当前步对应的 [`mw_motion::Time`]。
    #[must_use]
    pub fn time(&self) -> Time {
        self.time_at_step(self.step_index)
    }

    /// 当前步对应的向下取整整数毫秒时刻。
    #[must_use]
    pub fn time_ms(&self) -> u64 {
        let num = u128::from(self.step_index) * 25;
        self.origin_ms.saturating_add((num / 3) as u64)
    }

    /// 单步推进 `1/120` 秒，返回推进后的精确游戏时刻。
    pub fn advance_one(&mut self) -> Time {
        self.step_index = self.step_index.saturating_add(1);
        self.time()
    }

    /// 推进到不晚于 `target_ms` 的最大固定物理步，返回需要执行的步数。
    ///
    /// 观察频率（30 / 60 / 144 Hz）无论如何变化，相同游戏时刻到达的物理步序号完全一致。
    pub fn step_to_ms(&mut self, target_ms: u64) -> u64 {
        if target_ms <= self.origin_ms {
            return 0;
        }
        let elapsed_ms = u128::from(target_ms - self.origin_ms);
        let target_step = ((elapsed_ms * 3) / 25) as u64;
        if target_step <= self.step_index {
            return 0;
        }
        let delta = target_step - self.step_index;
        self.step_index = target_step;
        delta
    }

    /// 在传送、冻结或解冻边界重置时钟起点与步数，避免补帧或制造虚假冲量。
    pub fn reset_to_ms(&mut self, ms: u64) {
        self.origin_ms = ms;
        self.step_index = 0;
    }
}
