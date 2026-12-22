//! 视角换空间：视线不跳，歪着的部分再慢慢扶正。
use crate::math::{axis_angle, V3};
use mw_motion::Quat;

/// 扶正时最快转多快，弧度每秒。约 120 度每秒，再快容易晕。
const PEAK: f64 = 2.1;

/// 扶正最短用时，秒。
const SHORTEST: f64 = 0.25;

/// 在格子里看向哪。约定与玩家视角一致：偏航 0 朝 -z，向右转为正，抬头为正，弧度。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// 偏航。
    pub yaw: f64,
    /// 俯仰。
    pub pitch: f64,
}

impl Look {
    /// 换成镜头转动：镜头的 x 朝右、y 朝上、-z 朝前。
    #[must_use]
    pub fn turn(self) -> Quat {
        Quat::about([0.0, 1.0, 0.0], -self.yaw).then_inner(Quat::about([1.0, 0.0, 0.0], self.pitch))
    }
}

/// 扶正过程：从换空间那一刻的歪斜，平滑回到零。只影响画面，走路方向仍按 [`Look`] 算。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settle {
    axis: V3,
    angle: f64,
    span: f64,
    age: f64,
}

impl Settle {
    /// 已经是正的。
    pub const DONE: Self = Self {
        axis: [0.0, 1.0, 0.0],
        angle: 0.0,
        span: 0.0,
        age: 0.0,
    };

    fn from_tilt(tilt: Quat) -> Self {
        let (axis, angle) = axis_angle(tilt);
        if angle < 1e-6 {
            return Self::DONE;
        }
        // 平滑曲线中段的速度是平均的 1.5 倍，用时按它留够，转得多就转得久。
        Self {
            axis,
            angle,
            span: (1.5 * angle / PEAK).max(SHORTEST),
            age: 0.0,
        }
    }

    /// 推进一段时间，秒。
    pub fn advance(&mut self, dt: f64) {
        self.age = (self.age + dt.max(0.0)).min(self.span);
    }

    /// 是否已经扶正。
    #[must_use]
    pub fn done(&self) -> bool {
        self.age >= self.span
    }

    /// 此刻还剩的歪斜，乘在 [`Look::turn`] 的里侧。
    #[must_use]
    pub fn turn(&self) -> Quat {
        if self.done() {
            return Quat::IDENTITY;
        }
        let t = self.age / self.span;
        let left = 1.0 - t * t * (3.0 - 2.0 * t);
        Quat::about(self.axis, self.angle * left)
    }
}

/// 换空间以后的视角。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// 在新格子里看向哪。
    pub look: Look,
    /// 还没扶正的部分。
    pub settle: Settle,
}

impl View {
    /// 把外层里的镜头转动 `camera` 换到朝向为 `ground` 的格子里。
    ///
    /// `ground` 是脚下格子在外层的朝向，见 [`crate::Placed::turn_at`]；回到主世界时传
    /// [`Quat::IDENTITY`]。俯仰限制在正负 `pitch_limit` 以内，超出的部分并入扶正。
    #[must_use]
    pub fn reframe(camera: Quat, ground: Quat, pitch_limit: f64) -> Self {
        let local = ground.inverse().then_inner(camera);
        let ahead = local.apply([0.0, 0.0, -1.0]);
        let flat = ahead[0].hypot(ahead[2]);
        let pitch = ahead[1].atan2(flat);
        // 几乎正对头顶或脚底时视线没有水平方向，改用镜头上方判断面朝哪边。
        let heading = if flat > 1e-3 {
            ahead
        } else {
            local.apply([0.0, -ahead[1].signum(), 0.0])
        };
        let look = Look {
            yaw: heading[0].atan2(-heading[2]),
            pitch: pitch.clamp(-pitch_limit, pitch_limit),
        };
        Self {
            look,
            settle: Settle::from_tilt(look.turn().inverse().then_inner(local)),
        }
    }

    /// 外层里的镜头转动，直接用来画。
    #[must_use]
    pub fn camera(&self, ground: Quat) -> Quat {
        ground
            .then_inner(self.look.turn())
            .then_inner(self.settle.turn())
    }
}

#[cfg(test)]
mod tests {
    use crate::math::{axis_angle, from_axes};
    use mw_motion::Quat;

    #[test]
    fn axes_and_quaternion_agree_in_every_branch() {
        for (axis, angle) in [
            ([1.0, 0.0, 0.0], 3.1),
            ([0.0, 1.0, 0.0], 3.1),
            ([0.0, 0.0, 1.0], 3.1),
            ([0.6, 0.0, 0.8], 0.7),
        ] {
            let q = Quat::about(axis, angle);
            let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| q.apply(a));
            let back = from_axes(axes);
            let (_, off) = axis_angle(q.inverse().then_inner(back));
            assert!(off < 1e-7, "{axis:?} {angle}");
        }
    }
}
