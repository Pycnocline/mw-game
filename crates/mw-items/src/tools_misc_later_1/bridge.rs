//! 伸缩臂：内置一格最多 64 块，每 250 毫秒放出或收回一格，只收回自己放出的方块。

/// 内置存货上限（块）。
pub const BRIDGE_CAPACITY: u32 = 64;
/// 每放出或收回一格所需的游戏毫秒。
pub const BRIDGE_STEP_MS: u32 = 250;

/// 伸缩臂的一步动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeStep {
    /// 放出一格，消耗一块存货。
    Extended,
    /// 收回一格，存货加一。
    Retracted,
}

/// 伸缩臂状态：内置存货与已放出的块数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BridgeArm {
    stock: u32,
    placed: u32,
    signal: bool,
    acc_ms: u32,
}

impl BridgeArm {
    /// 空的伸缩臂。
    pub fn new() -> Self {
        Self::default()
    }

    /// 装入存货，返回放不下的块数（总存货含已放出的不超过 [`BRIDGE_CAPACITY`]）。
    pub fn load(&mut self, n: u32) -> u32 {
        let room = BRIDGE_CAPACITY - self.stock - self.placed;
        let put = n.min(room);
        self.stock += put;
        n - put
    }

    /// 输入信号电平：有信号放出，无信号收回。
    pub fn set_signal(&mut self, on: bool) {
        self.signal = on;
    }

    /// 内置存货。
    pub fn stock(&self) -> u32 {
        self.stock
    }

    /// 自己已放出、仍在场的块数。
    pub fn placed(&self) -> u32 {
        self.placed
    }

    /// 推进游戏时间，每累计满 250 毫秒做一步。`front_free` 表示前方一格能放，
    /// `tip_is_own` 表示最前端的方块仍是自己放出的；不满足时该步不动作且不累计。
    pub fn advance(&mut self, dt_ms: u32, front_free: bool, tip_is_own: bool) -> Vec<BridgeStep> {
        self.acc_ms += dt_ms;
        let mut steps = Vec::new();
        while self.acc_ms >= BRIDGE_STEP_MS {
            self.acc_ms -= BRIDGE_STEP_MS;
            if self.signal && self.stock > 0 && front_free {
                self.stock -= 1;
                self.placed += 1;
                steps.push(BridgeStep::Extended);
            } else if !self.signal && self.placed > 0 && tip_is_own {
                self.placed -= 1;
                self.stock += 1;
                steps.push(BridgeStep::Retracted);
            }
        }
        steps
    }
}
