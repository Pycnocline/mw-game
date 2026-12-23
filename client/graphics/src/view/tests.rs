//! 重投影、视线与抖动的核对。
use super::*;
use glam::{Vec3Swizzles, Vec4, Vec4Swizzles};

fn lens(eye: Vec3, yaw: f32) -> Lens {
    Lens {
        eye: eye.into(),
        forward: Vec3::new(yaw.sin(), -0.2, yaw.cos()).normalize(),
        up: Vec3::Y,
        fovy: 1.2,
        aspect: 16. / 9.,
        far: 400.,
        seconds: 0.,
    }
}

/// 重投影得到的上一帧位置与直接投影一致，误差以像素计。
fn error(a: Lens, b: Lens, at: Vec3) -> f32 {
    let (render, display) = ([960, 540], [1920, 1080]);
    let mut h = History::default();
    h.step(a, render, display);
    let step = h.step(b, render, display);
    assert!(!step.reset);
    let shift = Vec4::from(step.reprojection.size_jitter).zw();
    let local = at.as_dvec3() - b.eye;
    let clip = b.relative() * local.extend(1.);
    let jittered = Mat4::from_translation(shift.extend(0.)).as_dmat4() * clip;
    let mut ndc = (jittered / jittered.w).as_vec4();
    // 深度贴图存的是单精度值。
    ndc.z -= 1.;
    let back = Mat4::from_cols_array(&step.reprojection.world) * ndc;
    let direct = a.relative() * (at.as_dvec3() - a.eye).extend(1.);
    let want = (direct.truncate() / direct.w).as_vec3().xy();
    ((back.xy() / back.w - want) * Vec2::new(480., 270.)).length()
}

#[test]
fn reprojection_finds_the_previous_pixel_near_and_far_from_the_origin() {
    for base in [Vec3::ZERO, Vec3::new(100_000., 70., -80_000.)] {
        let a = lens(base, 0.1);
        let b = lens(base + Vec3::new(0.25, 0.125, 0.5), 0.13);
        for at in [Vec3::new(1., -1., 6.), Vec3::new(20., -9., 90.)] {
            let e = error(a, b, base + at);
            assert!(e < 0.1, "{base} {at}: {e}");
        }
    }
}

#[test]
fn a_rolled_camera_reprojects_and_its_rays_match_the_projection() {
    let a = lens(Vec3::ZERO, 0.1);
    let b = Lens {
        up: Vec3::new(0.4, -0.9, 0.1),
        ..lens(Vec3::new(0.2, 0.1, 0.3), 0.12)
    };
    let at = Vec3::new(1., -1., 6.);
    assert!(error(a, b, at) < 0.1);
    // 画面中心正上方的视线，投影回去仍在正上方。
    let rays = b.rays(Vec2::ZERO);
    let [corner, right] = [rays.corner, rays.right].map(|v| Vec4::from(v).truncate());
    let clip = b.view_proj() * (b.eye.as_vec3() + (corner + right * 0.5) * 3.).extend(1.);
    let ndc = clip.xy() / clip.w;
    assert!(ndc.distance(Vec2::Y) < 1e-3, "{ndc}");
}

#[test]
fn jitter_stays_inside_the_pixel_and_averages_out() {
    assert_eq!([phases(1920, 1920), phases(960, 1920)], [8, 32]);
    let sum: Vec2 = (0..32).map(|i| jitter(i, 32)).sum();
    assert!((sum / 32.).abs().max_element() < 0.05);
    for i in 0..200 {
        assert!(jitter(i, 72).abs().max_element() <= 0.5);
    }
}

#[test]
fn a_jump_or_an_explicit_reset_drops_the_history() {
    let size = [640, 360];
    let mut h = History::default();
    let here = lens(Vec3::ZERO, 0.);
    assert!(h.step(here, size, size).reset, "第一帧没有历史");
    assert!(!h.step(here, size, size).reset);
    assert!(h.step(lens(Vec3::X * 50., 0.), size, size).reset, "传送");
    h.reset();
    assert!(h.step(lens(Vec3::X * 50., 0.), size, size).reset);
}
