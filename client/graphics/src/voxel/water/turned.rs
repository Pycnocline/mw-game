//! 画平面倒影的相机：翻到水面另一边，并切掉和它同一边的东西。
use crate::view::{Lens, View};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// 视野横、竖各放宽多少倍。波纹主要把倒影上下拉开，竖向多留一些。
pub(super) const ROOM: Vec2 = Vec2::new(1.15, 1.35);
/// 贴着水面多画这么一点，水边才不会漏出缝。
const LAP: f32 = 0.02;

/// 翻到高度 `height` 的水面另一边的相机。
pub(super) fn turned(view: &View, eye: Vec3, height: f32) -> Lens {
    let row = |i| view.steady.row(i).truncate();
    let (forward, up) = (row(3).normalize(), row(1).normalize());
    // 投影矩阵前两行的长度是半视野正切的倒数。
    let half = Vec2::new(1. / row(0).length(), 1. / row(1).length()) * ROOM;
    Lens {
        eye: Vec3::new(eye.x, 2. * height - eye.y, eye.z).into(),
        forward: Vec3::new(forward.x, -forward.y, forward.z),
        // 镜头歪着时倒影跟着歪，盖住的范围才一样；反过来取，画面不上下颠倒。
        up: Vec3::new(-up.x, up.y, -up.z),
        fovy: half.y.atan() * 2.,
        aspect: half.x / half.y,
        far: view.rays.planes[1],
        // 只给运动通道用，倒影不算运动；草叶的摆动另按全局时间。
        seconds: 0.,
    }
}

/// 从 `eye` 画倒影时在多高处切开。着色器看 `eye` 比它高还是低来决定留哪一边，所以贴着水面时
/// 少留一些，切口始终在视点和水面之间；从上往下看时不多留。
pub(super) fn cut_at(eye: Vec3, height: f32) -> f32 {
    height - ((height - eye.y) * 0.5).clamp(0., LAP)
}

/// 剔除用的矩阵：近裁剪面换成水面，整个和 `eye` 在同一边的区块不画。
pub(super) fn kept(view_proj: Mat4, eye: Vec3, height: f32) -> Mat4 {
    // 远裁剪面是第四行减第三行，系数取得小，它就退到天边去。
    let side = if eye.y > height { -1. } else { 1. };
    let near = Vec4::new(0., 1., 0., -cut_at(eye, height)) * side * 1e-5;
    let mut t = view_proj.transpose();
    t.z_axis = near;
    t.transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking(eye: Vec3, forward: Vec3, up: Vec3) -> View {
        let lens = Lens {
            eye: eye.into(),
            forward,
            up,
            fovy: 1.2,
            aspect: 1.6,
            far: 4000.,
            seconds: 0.,
        };
        View {
            steady: lens.view_proj(),
            raster: lens.view_proj(),
            eye_proj: lens.eye_proj(),
            mip_bias: 0.,
            turn: 0,
            rays: lens.rays(Vec2::ZERO),
            encoding: crate::pipeline::Encoding::Linear,
        }
    }

    #[test]
    fn every_flat_reflection_is_inside_the_turned_view() {
        let eye = Vec3::new(120., 70., -340.);
        let height = 62.9;
        for (pitch, roll) in [
            (-0.9f32, 0f32),
            (-0.35, 0.),
            (-0.1, 0.),
            (0.2, 0.),
            (-0.35, 0.8),
        ] {
            let forward = Vec3::new(0.6 * pitch.cos(), pitch.sin(), -0.8 * pitch.cos());
            // 站在大环上时镜头会歪。
            let up = glam::Quat::from_axis_angle(forward, roll) * Vec3::Y;
            let view = looking(eye, forward, up);
            let turned = turned(&view, eye, height).view_proj();
            let r = &view.rays;
            for (x, y) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.), (0.5, 0.5)] {
                let v = |a: [f32; 4]| Vec3::new(a[0], a[1], a[2]);
                let to = v(r.corner) + v(r.right) * x + v(r.down) * y;
                if to.y > -0.01 {
                    continue;
                }
                let on_water = eye + to * ((height - eye.y) / to.y);
                let away = on_water + Vec3::new(to.x, -to.y, to.z) * 7.;
                let [a, b] = [on_water, away].map(|p| turned.project_point3(p));
                // 反射光线在倒过来的画面里缩成一个点，并且留有余地。
                assert!(a.truncate().distance(b.truncate()) < 2e-3, "{a} {b}");
                assert!(a.x.abs() < 0.9 && a.y.abs() < 0.76, "{a}");
            }
        }
    }

    #[test]
    fn chunks_wholly_under_water_are_not_drawn() {
        use mw_scene::voxel::Frustum;
        let eye = Vec3::new(8., 70., 8.);
        let lens = turned(
            &looking(eye, Vec3::new(0., -0.2, -1.).normalize(), Vec3::Y),
            eye,
            62.9,
        );
        let f = Frustum::from_view_proj(kept(lens.view_proj(), lens.eye.as_vec3(), 62.9));
        assert!(!f.intersects_aabb([0., 32., -64.], [16., 48., -48.]));
        assert!(f.intersects_aabb([0., 48., -64.], [16., 64., -48.]));
        assert!(f.intersects_aabb([0., 64., -900.], [16., 80., -884.]));
    }

    #[test]
    fn the_cut_tells_which_side_the_eye_is_on_even_at_the_surface() {
        let height = 62.9;
        for off in [0.0005, 0.005, 0.015, 0.03, 3.] {
            for (y, over) in [(height - off, false), (height + off, true)] {
                let cut = cut_at(Vec3::new(0., y, 0.), height);
                assert_eq!(y > cut, over, "{off}");
                assert!((height - LAP..=height).contains(&cut));
            }
        }
    }

    #[test]
    fn from_under_water_only_what_is_in_the_water_is_drawn() {
        use mw_scene::voxel::Frustum;
        for depth in [0.005, 2.] {
            let eye = Vec3::new(8., 62.9 - depth, 8.);
            let ahead = Vec3::new(0., 0.2, -1.).normalize();
            let lens = turned(&looking(eye, ahead, Vec3::Y), eye, 62.9);
            let f = Frustum::from_view_proj(kept(lens.view_proj(), lens.eye.as_vec3(), 62.9));
            assert!(f.intersects_aabb([0., 32., -64.], [16., 48., -48.]));
            assert!(f.intersects_aabb([0., 48., -64.], [16., 64., -48.]));
            assert!(!f.intersects_aabb([0., 64., -64.], [16., 80., -48.]));
        }
    }
}
