//! 画质选择与场景写法。
use crate::upscale::Method;

/// 场景的画质选择。界面始终按窗口原生分辨率绘制，不受影响。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// 渲染比例，每条边占窗口的几成；1 为原生分辨率。
    pub scale: f32,
    /// 开启时域超分。比例为 1 时只起抗锯齿作用。
    pub temporal: bool,
    /// 时域超分的锐化强度，0 到 1。
    pub sharpness: f32,
    /// 时域超分首选算法。
    pub method: Method,
}

impl Quality {
    /// 最低渲染比例。
    pub const MIN_SCALE: f32 = 0.33;

    pub(super) fn clamped(self) -> Self {
        let or = |v: f32, d| if v.is_finite() { v } else { d };
        Self {
            scale: or(self.scale, 1.).clamp(Self::MIN_SCALE, 1.),
            temporal: self.temporal,
            method: self.method,
            sharpness: or(self.sharpness, 0.).clamp(0., 1.),
        }
    }
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            scale: 1.,
            temporal: false,
            sharpness: 0.3,
            method: Method::General,
        }
    }
}

/// 场景颜色怎么写，由着色器包和设置决定。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode {
    /// 写线性亮度，由后处理映射到窗口。
    pub linear: bool,
    /// 固定单采样，不随窗口设置。
    pub single: bool,
}
