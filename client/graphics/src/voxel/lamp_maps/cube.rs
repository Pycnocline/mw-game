//! 从灯的位置朝六个方向看的投影。
use glam::{Mat4, Vec3};

/// 与着色器里的 `LAMP_NEAR`、`LAMP_FAR` 一致。
const NEAR: f32 = 0.1;
const FAR: f32 = 17.;

/// 以灯为原点的六面投影，顺序同着色器的 `lamp_face`。比直角略宽，接缝两边都取得到。
pub fn projections() -> [Mat4; 6] {
    let wide = Mat4::perspective_rh(2. * 1.03f32.atan(), 1., NEAR, FAR);
    [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ]
    .map(|dir| {
        let up = if dir.y == 0. { Vec3::Y } else { Vec3::X };
        wide * Mat4::look_to_rh(Vec3::ZERO, dir, up)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 着色器按最长的轴挑面；那一面的投影必须装得下这个方向。
    #[test]
    fn every_direction_lands_inside_its_face() {
        let faces = projections();
        for i in 0..2000 {
            let y = 1. - (i as f32 + 0.5) / 1000.;
            let (s, c) = (i as f32 * 2.399_963).sin_cos();
            let v = Vec3::new(c, 0., s) * (1. - y * y).max(0.).sqrt() + Vec3::Y * y;
            let a = v.abs();
            let axis = (0..3).max_by(|&i, &j| a[i].total_cmp(&a[j])).unwrap();
            let face = axis * 2 + usize::from(v[axis] < 0.);
            let p = faces[face].project_point3(v * 5.);
            assert!(p.x.abs() <= 1. && p.y.abs() <= 1., "{v} {p}");
            assert!((0. ..1.).contains(&p.z), "{v} {p}");
        }
    }
}
