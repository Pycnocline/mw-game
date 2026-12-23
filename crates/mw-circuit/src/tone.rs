//! 指示灯的颜色档。

use mw_signal::MAX_LEVEL;

/// 指示灯按强度显示的颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    /// 绿：没有信号，正常。
    Green,
    /// 黄：信号不满，告警。
    Yellow,
    /// 红：满强度信号，故障。
    Red,
}

impl Tone {
    pub(crate) const ALL: [(Self, &'static str); 3] = [
        (Self::Green, ""),
        (Self::Yellow, "_yellow"),
        (Self::Red, "_red"),
    ];

    pub(crate) fn of(level: u8) -> Self {
        match level {
            0 => Self::Green,
            MAX_LEVEL => Self::Red,
            _ => Self::Yellow,
        }
    }
}
