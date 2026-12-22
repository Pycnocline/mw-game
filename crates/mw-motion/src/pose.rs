//! 姿态：一个空间此刻的位置、朝向和速度，以及坐标互换。
use crate::quat::{add, cross, scale, Quat};

/// 空间相对外层的姿态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// 空间原点的位置，格。
    pub at: [f64; 3],
    /// 朝向。
    pub turn: Quat,
    /// 原点的速度，格每秒。
    pub velocity: [f64; 3],
    /// 角速度，方向是转轴，长度是弧度每秒。
    pub spin: [f64; 3],
}

impl Pose {
    /// 与外层重合且不动。
    pub const REST: Self = Self {
        at: [0.0; 3],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };

    /// 空间内的点换到外层。
    #[must_use]
    pub fn point_out(&self, p: [f64; 3]) -> [f64; 3] {
        add(self.at, self.turn.apply(p))
    }

    /// 外层的点换到空间内。
    #[must_use]
    pub fn point_in(&self, p: [f64; 3]) -> [f64; 3] {
        self.turn.inverse().apply(add(p, scale(self.at, -1.0)))
    }

    /// 空间内的方向换到外层。
    #[must_use]
    pub fn way_out(&self, d: [f64; 3]) -> [f64; 3] {
        self.turn.apply(d)
    }

    /// 外层的方向换到空间内。
    #[must_use]
    pub fn way_in(&self, d: [f64; 3]) -> [f64; 3] {
        self.turn.inverse().apply(d)
    }

    /// 外层某点处，跟着空间走的表面有多快。上下空间时用它加减速度。
    #[must_use]
    pub fn surface_velocity(&self, p: [f64; 3]) -> [f64; 3] {
        let arm = add(p, scale(self.at, -1.0));
        add(self.velocity, cross(self.spin, arm))
    }

    /// 自己是外层，`inner` 是挂在自己里面的姿态，合成一个。
    #[must_use]
    pub fn carry(&self, inner: &Pose) -> Pose {
        let at = self.point_out(inner.at);
        Pose {
            at,
            turn: self.turn.then_inner(inner.turn),
            velocity: add(self.surface_velocity(at), self.turn.apply(inner.velocity)),
            spin: add(self.spin, self.turn.apply(inner.spin)),
        }
    }
}
