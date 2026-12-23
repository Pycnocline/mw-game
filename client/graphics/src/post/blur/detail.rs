//! 景深画得多细：虚化层的行数和每个像素的取样数。

/// 画得多细。降档时只改这里。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// 虚化层最多几行；窗口不到两倍高时用窗口的一半。
    pub lines: u32,
    /// 每个像素在圆盘里取多少个点。
    pub samples: u32,
}

impl Detail {
    pub const BEST: Self = Self {
        lines: 720,
        samples: 80,
    };

    /// 虚化层的尺寸。
    pub(super) fn size(self, [width, height]: [u32; 2]) -> [u32; 2] {
        let lines = (height / 2).clamp(1, self.lines.max(1));
        let wide = f64::from(width) * f64::from(lines) / f64::from(height.max(1));
        [(wide.round() as u32).max(1), lines]
    }
}
