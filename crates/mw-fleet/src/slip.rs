//! 画面和真实位置之间暂时的差：位置改正时画面不跳，差的那点很快抹平。
use mw_motion::{Pose, Quat};

/// 每秒抹掉多少，越大越快。
const FADE: f64 = 8.0;
/// 差得比这还远就直接跳过去，格。
const HOPELESS: f64 = 16.0;

#[derive(Clone, Copy)]
pub(crate) struct Slip {
    at: [f64; 3],
    turn: Quat,
}

impl Default for Slip {
    fn default() -> Self {
        Self {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        }
    }
}

impl Slip {
    /// 真实位置刚从 `was` 改成 `is`，画面留在原处。
    pub fn absorb(&mut self, was: &Pose, is: &Pose) {
        self.at = std::array::from_fn(|i| self.at[i] + was.at[i] - is.at[i]);
        let turn = was.turn.then_inner(is.turn.inverse());
        self.turn = short(self.turn.then_inner(turn));
        if length(self.at) > HOPELESS {
            *self = Self::default();
        }
    }

    pub fn fade(&mut self, dt: f64) {
        let k = (-FADE * dt).exp();
        self.at = self.at.map(|v| v * k);
        let [x, y, z, w] = self.turn.0;
        self.turn = short(Quat([x * k, y * k, z * k, w]));
    }

    /// 画在哪。
    pub fn show(&self, pose: &Pose) -> Pose {
        Pose {
            at: std::array::from_fn(|i| pose.at[i] + self.at[i]),
            turn: short(self.turn.then_inner(pose.turn)),
            ..*pose
        }
    }
}

/// 归一化，两种写法里取转得少的那种。
pub(crate) fn short(q: Quat) -> Quat {
    let size = q.0.iter().map(|v| v * v).sum::<f64>().sqrt();
    if size < 1e-9 {
        return Quat::IDENTITY;
    }
    let sign = if q.0[3] < 0.0 { -1.0 } else { 1.0 };
    Quat(q.0.map(|v| v * sign / size))
}

pub(crate) fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|v| v * v).sum::<f64>().sqrt()
}
