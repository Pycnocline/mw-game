//! 受击乘色变红的时间曲线、颜色常量与表现事件类型。

/// 受击变红保持全强度的时长（毫秒）。
pub const HURT_HOLD_MS: u64 = 150;
/// 受击变红从全强度线性衰减到 0 的时长（毫秒）。
pub const HURT_FADE_MS: u64 = 150;
/// 受击变红总时长（毫秒）。
pub const HURT_TOTAL_MS: u64 = HURT_HOLD_MS + HURT_FADE_MS;
/// 受击乘色目标 `(R, G, B)`。
pub const HURT_TINT: [f32; 3] = [1.0, 0.35, 0.35];

/// 根据经过的毫秒数计算受击变红强度（`0.0..=1.0`）：
/// `0..=150 ms` 为 `1.0`，`150..300 ms` 线性降到 `0.0`，`>=300 ms` 为 `0.0`。
pub fn hurt_intensity(elapsed_ms: u64) -> f32 {
    if elapsed_ms <= HURT_HOLD_MS {
        1.0
    } else if elapsed_ms >= HURT_TOTAL_MS {
        0.0
    } else {
        1.0 - (elapsed_ms - HURT_HOLD_MS) as f32 / HURT_FADE_MS as f32
    }
}

/// 一条生物受击表现事件，供命中火花（#2609）或死亡动画（#2612）复用。
#[derive(Clone, Debug, PartialEq)]
pub struct ActorHurtEvent {
    /// 受击生物编号。
    pub actor_id: u64,
    /// 受击时的世界坐标（格）；若当时无可见位姿则为 `None`。
    pub pos: Option<[f32; 3]>,
    /// 是否由本地近战预测触发。
    pub predicted: bool,
}
