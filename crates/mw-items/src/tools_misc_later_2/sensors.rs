//! 传感器：日照传感器（白天输出，夜晚相反，可翻转）与月相传感器（1 至 8 档强度）。

/// 月相总数，对应输出强度 1 至 8 档。
pub const MOON_PHASES: u8 = 8;

/// 日照传感器。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DaylightSensor {
    inverted: bool,
}

impl DaylightSensor {
    /// 翻转输出（白天变无信号、夜晚变有信号）。
    pub fn flip(&mut self) {
        self.inverted = !self.inverted;
    }

    /// 是否已翻转。
    pub fn inverted(&self) -> bool {
        self.inverted
    }

    /// 当前输出：未翻转时白天有信号、夜晚无；翻转后相反。
    pub fn output(&self, is_day: bool) -> bool {
        is_day != self.inverted
    }
}

/// 月相传感器的输出强度：月相序号 0 至 7 对应 1 至 8 档，超出返回 `None`。
pub fn moon_strength(phase: u8) -> Option<u8> {
    (phase < MOON_PHASES).then_some(phase + 1)
}
