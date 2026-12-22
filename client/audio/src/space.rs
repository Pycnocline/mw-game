//! 声音所处的空间：方位、水下、室内。混音器只做决定，滤波和混响由后端实现。

use crate::Channel;

/// 水下听到的高频上限（赫兹）。
const UNDERWATER_HZ: f32 = 800.0;
/// 屋里听外面的雨雷，高频上限（赫兹）与音量。
const SHELTERED_HZ: f32 = 1_500.0;
const SHELTERED_GAIN: f32 = 0.6;
/// 最偏时的声像，不把声音完全甩到一只耳朵。
const MAX_PAN: f32 = 0.8;

/// 一条播放指令的空间效果。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Space {
    /// 左右声像，`-1.0`（左）到 `1.0`（右）。
    pub pan: f32,
    /// 低通截止频率；`None` 表示不过滤。
    pub cutoff_hz: Option<f32>,
    /// 是否带室内的短混响。
    pub room: bool,
}

/// 听者所在的环境。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surroundings {
    pub underwater: bool,
    /// 头顶有遮挡。
    pub sheltered: bool,
}

/// 按环境、通道和方位算出空间效果与附带的音量系数。`right` 是听者右手方向的水平单位向量。
pub(crate) fn place(
    env: Surroundings,
    channel: Channel,
    at: Option<[f32; 3]>,
    listener: Option<[f32; 3]>,
    right: [f32; 2],
) -> (Space, f32) {
    let mut space = Space::default();
    let mut gain = 1.0;
    if channel == Channel::Ui {
        return (space, gain);
    }
    if let (Some(a), Some(l)) = (at, listener) {
        let (dx, dz) = (a[0] - l[0], a[2] - l[2]);
        // 一格以内的声音（自己的脚步）留在正中，再远才逐渐偏向一侧。
        let dist = dx.hypot(dz).max(1.5);
        let pan = (dx * right[0] + dz * right[1]) / dist * MAX_PAN;
        if pan.is_finite() {
            space.pan = pan.clamp(-MAX_PAN, MAX_PAN);
        }
    }
    if env.underwater {
        space.cutoff_hz = Some(UNDERWATER_HZ);
    } else if env.sheltered {
        if channel == Channel::Ambient {
            space.cutoff_hz = Some(SHELTERED_HZ);
            gain = SHELTERED_GAIN;
        } else {
            space.room = true;
        }
    }
    (space, gain)
}
