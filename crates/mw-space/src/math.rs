//! 本包内部用的向量小工具。
use mw_motion::Quat;

pub(crate) type V3 = [f64; 3];

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 三个互相垂直、构成右手系的单位方向换成转动：x、y、z 轴分别转到它们。
pub(crate) fn from_axes([x, y, z]: [V3; 3]) -> Quat {
    // 四个分量里挑最大的那个做除数，避免除以接近零的数。
    let trace = x[0] + y[1] + z[2];
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [
            (y[2] - z[1]) / s,
            (z[0] - x[2]) / s,
            (x[1] - y[0]) / s,
            s / 4.0,
        ]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [
            s / 4.0,
            (y[0] + x[1]) / s,
            (z[0] + x[2]) / s,
            (y[2] - z[1]) / s,
        ]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [
            (y[0] + x[1]) / s,
            s / 4.0,
            (z[1] + y[2]) / s,
            (z[0] - x[2]) / s,
        ]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [
            (z[0] + x[2]) / s,
            (z[1] + y[2]) / s,
            s / 4.0,
            (x[1] - y[0]) / s,
        ]
    };
    Quat(q)
}

/// 转动拆成单位轴和 `[0, π]` 内的角度。
pub(crate) fn axis_angle(q: Quat) -> (V3, f64) {
    let [x, y, z, w] = q.0;
    let sin = x.hypot(y).hypot(z);
    if sin < 1e-12 {
        return ([0.0, 1.0, 0.0], 0.0);
    }
    // 正反两个四元数是同一个转动，取短的那边。
    let k = if w < 0.0 { -1.0 / sin } else { 1.0 / sin };
    ([x * k, y * k, z * k], 2.0 * sin.atan2(w.abs()))
}
