//! 环面重力的范围：什么时候归环管，什么时候还给世界。

/// 低于这个高度就进入环面重力，格。
pub const FIELD_ENTER: f64 = 12.0;

/// 高于这个高度才离开环面重力，格。比进入高，站在边界上不会来回翻。
pub const FIELD_LEAVE: f64 = 16.0;

/// 一个物体受哪边重力的状态。
///
/// 只管一座环。几座环重叠时由调用方按优先级挑一座，不把方向相加：
/// 相反的两个方向加起来是零，人会悬空乱转。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GravityField {
    inside: bool,
}

impl GravityField {
    /// 用已知状态建立，读档和联机校正时用。
    #[must_use]
    pub fn new(inside: bool) -> Self {
        Self { inside }
    }

    /// 是否正受环面重力。
    #[must_use]
    pub fn inside(self) -> bool {
        self.inside
    }

    /// 按当前离环面的高度更新，返回这次是否切换了。
    pub fn update(&mut self, h: f64) -> bool {
        let limit = if self.inside {
            FIELD_LEAVE
        } else {
            FIELD_ENTER
        };
        let next = h < limit;
        std::mem::replace(&mut self.inside, next) != next
    }
}
