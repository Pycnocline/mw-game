//! 朝向，用单位四元数表示。

/// 单位四元数，依次是 x、y、z、w。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat(pub [f64; 4]);

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    a.map(|v| v * k)
}

/// 归一化；太短或不是有限值时没有方向。
pub(crate) fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let len = a[0].hypot(a[1]).hypot(a[2]);
    (len.is_finite() && len > 1e-9).then(|| scale(a, 1.0 / len))
}

impl Quat {
    /// 不转。
    pub const IDENTITY: Self = Self([0.0, 0.0, 0.0, 1.0]);

    /// 绕单位轴 `axis` 按右手方向转 `angle` 弧度。
    #[must_use]
    pub fn about(axis: [f64; 3], angle: f64) -> Self {
        let (sin, cos) = (angle / 2.0).sin_cos();
        Self([axis[0] * sin, axis[1] * sin, axis[2] * sin, cos])
    }

    /// 先按 `inner` 转，再按自己转。
    #[must_use]
    pub fn then_inner(self, inner: Self) -> Self {
        let ([ax, ay, az, aw], [bx, by, bz, bw]) = (self.0, inner.0);
        Self([
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ])
    }

    /// 反方向的转动。
    #[must_use]
    pub fn inverse(self) -> Self {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w])
    }

    /// 转动一个方向。
    #[must_use]
    pub fn apply(self, v: [f64; 3]) -> [f64; 3] {
        let [x, y, z, w] = self.0;
        let axis = [x, y, z];
        let t = scale(cross(axis, v), 2.0);
        add(add(v, scale(t, w)), cross(axis, t))
    }

    pub(crate) fn normalized(self) -> Option<Self> {
        let len = self.0.iter().map(|v| v * v).sum::<f64>().sqrt();
        (len.is_finite() && len > 1e-9).then(|| Self(self.0.map(|v| v / len)))
    }
}
