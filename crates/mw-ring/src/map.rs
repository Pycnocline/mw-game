//! 平地坐标与世界坐标互换，以及局部方向和拉伸。两个方向都是闭式解，不迭代。
use crate::shape::{wrap, RingShape};

/// 平地坐标。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flat {
    /// 沿环位置。
    pub u: f64,
    /// 离地面的高度，地面以下为负。
    pub h: f64,
    /// 绕截面位置。
    pub s: f64,
}

/// 某处的三个单位方向，用世界坐标表示，构成右手系。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// `u` 增大的方向。
    pub along: [f64; 3],
    /// 向上，即重力的反方向。
    pub up: [f64; 3],
    /// `s` 增大的方向。
    pub around: [f64; 3],
}

/// 平地上一格对应的真实长度。高度方向恒为 1。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// 沿环方向的倍数。
    pub along: f64,
    /// 绕截面方向的倍数。
    pub around: f64,
}

impl RingShape {
    /// 平地坐标换成相对圆心的世界坐标。
    ///
    /// `h` 应大于负的圆角半径，否则已经越过截面中线，换不回来。
    #[must_use]
    pub fn to_world(&self, p: Flat) -> [f64; 3] {
        let c = self.section(p.s);
        let (sin, cos) = (p.u / self.radius()).sin_cos();
        let lift = self.rim() + p.h;
        let r = self.radius() + lift * c.radial;
        [r * sin, -r * cos, c.center + lift * c.axial]
    }

    /// 相对圆心的世界坐标换成平地坐标，`u` 和 `s` 归到一圈以内。
    ///
    /// 环的轴线上 `u` 没有定义，返回其中一个值；远离环面时调用方应先看 `h`。
    #[must_use]
    pub fn to_flat(&self, [x, y, z]: [f64; 3]) -> Flat {
        let (rim, deck, half) = (self.rim(), self.deck_width(), self.outer_start());
        let edge = deck / 2.0;
        let q = x.hypot(y) - self.radius();
        let u = x.atan2(-y) * self.radius();
        let (h, s) = if z > edge {
            let d = z - edge;
            (q.hypot(d) - rim, deck + rim * d.atan2(-q))
        } else if z < -edge {
            let d = -z - edge;
            (q.hypot(d) - rim, half + deck + rim * d.atan2(q))
        } else if q < 0.0 {
            (-q - rim, z + edge)
        } else {
            (q - rim, half + edge - z)
        };
        Flat {
            u: wrap(u, f64::from(self.along())),
            h,
            s: wrap(s, f64::from(self.around())),
        }
    }

    /// 该处的三个方向，与高度无关。
    #[must_use]
    pub fn frame(&self, u: f64, s: f64) -> Frame {
        let c = self.section(s);
        let (sin, cos) = (u / self.radius()).sin_cos();
        Frame {
            along: [cos, sin, 0.0],
            up: [c.radial * sin, -c.radial * cos, c.axial],
            around: [c.axial * sin, -c.axial * cos, -c.radial],
        }
    }

    /// 该处平地一格对应的真实长度。
    #[must_use]
    pub fn stretch(&self, h: f64, s: f64) -> Stretch {
        let lift = self.rim() + h;
        let along = (self.radius() + lift * self.section(s).radial) / self.radius();
        let around = match self.zone(s) {
            crate::Zone::Rim => lift / self.rim(),
            _ => 1.0,
        };
        Stretch { along, around }
    }

    /// 从 `a` 到 `b` 的最短平地位移，两个方向都会走近的那一边。
    #[must_use]
    pub fn delta(&self, a: Flat, b: Flat) -> Flat {
        Flat {
            u: nearest(b.u - a.u, f64::from(self.along())),
            h: b.h - a.h,
            s: nearest(b.s - a.s, f64::from(self.around())),
        }
    }

    /// 两点的世界直线距离。触达判定用它，不用平地距离。
    #[must_use]
    pub fn distance(&self, a: Flat, b: Flat) -> f64 {
        let (a, b) = (self.to_world(a), self.to_world(b));
        (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
    }
}

/// 归到 `[-n/2, n/2)`。
fn nearest(d: f64, n: f64) -> f64 {
    wrap(d + n / 2.0, n) - n / 2.0
}
