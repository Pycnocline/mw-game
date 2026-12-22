//! 格子的形状：直的，或者弯成环面。
use mw_ring::{Flat, RingShape};

/// 格子坐标与空间内坐标怎么对应。
///
/// 格子坐标依次是 x、y、z，y 朝上。环面里它们是沿环、离地高度、绕截面。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grid {
    /// 直格子，摆出来就是原样，用于载具和平台。
    Straight,
    /// 环面表皮摊平后的格子，沿环和绕截面都首尾相接。
    Ring(RingShape),
}

impl Grid {
    /// 格子里的点在空间内的位置。
    #[must_use]
    pub fn bend(&self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Straight => p,
            Self::Ring(ring) => ring.to_world(flat(p)),
        }
    }

    /// 空间内的位置对应格子里的哪一点。环面的结果已归到一圈以内。
    #[must_use]
    pub fn unbend(&self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Straight => p,
            Self::Ring(ring) => {
                let f = ring.to_flat(p);
                [f.u, f.h, f.s]
            }
        }
    }

    /// 格子三个轴在空间内各指向哪，都是单位方向，构成右手系。第二个就是当地的上方。
    #[must_use]
    pub fn axes(&self, p: [f64; 3]) -> [[f64; 3]; 3] {
        match self {
            Self::Straight => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            Self::Ring(ring) => {
                let f = ring.frame(p[0], p[2]);
                [f.along, f.up, f.around]
            }
        }
    }

    /// 真实速度折算成格子坐标每秒的变化。
    #[must_use]
    pub fn pace(&self, p: [f64; 3], velocity: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Straight => velocity,
            Self::Ring(ring) => {
                let k = ring.stretch(p[1], p[2]);
                [velocity[0] / k.along, velocity[1], velocity[2] / k.around]
            }
        }
    }

    /// 把绕过整圈的坐标收回一圈以内。直格子原样返回。
    #[must_use]
    pub fn unwind(&self, p: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Straight => p,
            Self::Ring(ring) => [
                p[0].rem_euclid(f64::from(ring.along())),
                p[1],
                p[2].rem_euclid(f64::from(ring.around())),
            ],
        }
    }

    /// `p` 的等价坐标里离 `to` 最近的一个。直格子原样返回，环面会加减整圈。
    #[must_use]
    pub fn near(&self, p: [f64; 3], to: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Straight => p,
            Self::Ring(ring) => {
                let d = ring.delta(flat(to), flat(p));
                [to[0] + d.u, p[1], to[2] + d.s]
            }
        }
    }

    /// 从格子里的 `from` 出发，沿空间内的直线走 `distance` 格以后，落在格子里的哪里。
    ///
    /// `dir` 按 `from` 处格子三个轴的方向给出。环面的结果接着 `from` 往外数，不归一，
    /// 跨过接缝时坐标不跳。
    #[must_use]
    pub fn sight(&self, from: [f64; 3], dir: [f64; 3], distance: f64) -> [f64; 3] {
        let start = self.bend(from);
        let axes = self.axes(from);
        let to = [0, 1, 2].map(|i| {
            let along: f64 = (0..3).map(|a| axes[a][i] * dir[a]).sum();
            start[i] + along * distance
        });
        match self {
            Self::Straight => to,
            Self::Ring(ring) => {
                let d = ring.delta(flat(from), ring.to_flat(to));
                [from[0] + d.u, from[1] + d.h, from[2] + d.s]
            }
        }
    }
}

fn flat([u, h, s]: [f64; 3]) -> Flat {
    Flat { u, h, s }
}
