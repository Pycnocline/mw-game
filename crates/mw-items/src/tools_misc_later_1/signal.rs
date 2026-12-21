//! 信号类方块：拉杆（持续信号开关）与点火口（收到信号放出火焰，不耗燃料）。

/// 点火口一次放出火焰的时长，毫秒（5 秒）。
pub const IGNITION_FLAME_MS: u32 = 5_000;

/// 拉杆：持续信号开关，没有定时。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lever {
    on: bool,
}

impl Lever {
    /// 拨动一次，返回拨动后的状态。
    pub fn toggle(&mut self) -> bool {
        self.on = !self.on;
        self.on
    }

    /// 当前输出：开则持续输出信号。
    pub fn output(&self) -> bool {
        self.on
    }
}

/// 点火口：信号由无变有时点燃，火焰烧 [`IGNITION_FLAME_MS`]；不耗燃料。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IgnitionPort {
    left_ms: u32,
    signal: bool,
}

impl IgnitionPort {
    /// 输入信号电平；仅在上升沿点燃（再次触发把剩余时长重置为满，不叠加）。
    pub fn set_signal(&mut self, on: bool) {
        if on && !self.signal {
            self.left_ms = IGNITION_FLAME_MS;
        }
        self.signal = on;
    }

    /// 推进游戏时间。
    pub fn advance(&mut self, dt_ms: u32) {
        self.left_ms = self.left_ms.saturating_sub(dt_ms);
    }

    /// 火焰是否正在燃烧。
    pub fn burning(&self) -> bool {
        self.left_ms > 0
    }

    /// 火焰剩余毫秒数。
    pub fn left_ms(&self) -> u32 {
        self.left_ms
    }

    /// 每次点火消耗的燃料：恒为 0。
    pub fn fuel_cost(&self) -> u32 {
        0
    }
}
