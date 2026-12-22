//! 游戏时间。整数毫秒加不足一毫秒的零头，跑上千小时也不丢精度。

/// 一个时刻。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Time {
    /// 从世界开始起的整毫秒数。
    pub ms: i64,
    /// 不足一毫秒的部分，取值 `[0, 1)`。画面在两次更新之间取中间时刻时用。
    pub part: f64,
}

impl Time {
    /// 整毫秒的时刻。
    #[must_use]
    pub fn from_ms(ms: i64) -> Self {
        Self { ms, part: 0.0 }
    }

    /// 从 `start` 到这一刻的毫秒数。先减整数再转浮点，绝对时间再大也精确。
    #[must_use]
    pub fn since(self, start: i64) -> f64 {
        self.ms.saturating_sub(start) as f64 + self.part
    }
}
