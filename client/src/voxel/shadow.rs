//! Sun shadow projection: an orthographic box that follows the viewer and
//! snaps to shadow-map texels, so shadow edges do not crawl when the camera moves.
use glam::{Mat4, Vec3};

/// Light view-projection for a shadow map of `resolution` texels covering a
/// box of half-width `radius` blocks around `eye`. Depth range is 0..1.
pub fn shadow_matrix(eye: Vec3, sun_dir: Vec3, radius: f32, resolution: u32) -> Mat4 {
    let dir = sun_dir.normalize();
    let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let right = up.cross(dir).normalize();
    let up = dir.cross(right);
    let texel = 2. * radius / resolution as f32;
    let snap = |v: f32| (v / texel).round() * texel;
    let anchor = right * snap(eye.dot(right)) + up * snap(eye.dot(up)) + dir * eye.dot(dir);
    let distance = radius * 3.;
    let view = Mat4::look_at_rh(anchor + dir * distance, anchor, up);
    Mat4::orthographic_rh(-radius, radius, -radius, radius, 0.1, distance + radius) * view
}

/// True when the sun is high enough to cast useful shadows.
pub fn sun_casts_shadows(sun_dir: [f32; 3]) -> bool {
    sun_dir[1] > 0.05
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN: Vec3 = Vec3::new(0.4, 0.8, 0.3);

    fn ndc(m: Mat4, p: Vec3) -> Vec3 {
        let c = m * p.extend(1.);
        c.truncate() / c.w
    }

    #[test]
    fn viewer_surroundings_fall_inside_the_clip_box() {
        let eye = Vec3::new(10.3, 20.7, -5.1);
        let m = shadow_matrix(eye, SUN, 64., 2048);
        for p in [
            eye,
            eye + Vec3::new(60., 0., 0.),
            eye + Vec3::new(0., -30., 60.),
        ] {
            let n = ndc(m, p);
            assert!(
                n.x.abs() <= 1. && n.y.abs() <= 1. && (0. ..=1.).contains(&n.z),
                "{p} -> {n}"
            );
        }
    }

    #[test]
    fn sub_texel_movement_keeps_the_matrix_and_a_full_texel_shifts_it() {
        let texel = 2. * 64. / 2048.;
        let dir = SUN.normalize();
        let right = Vec3::Y.cross(dir).normalize();
        let up = dir.cross(right);
        // Start exactly on a texel centre so a 0.2 texel move rounds back.
        let a = right * texel * 10. + up * texel * 7. + dir * 5.;
        let base = shadow_matrix(a, SUN, 64., 2048);
        let same = shadow_matrix(a + right * texel * 0.2, SUN, 64., 2048);
        assert!(base.abs_diff_eq(same, 1e-5));
        let moved = shadow_matrix(a + right * texel * 1.2, SUN, 64., 2048);
        let p = Vec3::new(5., 4., 9.);
        let shift = (ndc(moved, p).x - ndc(base, p).x) * 1024.;
        assert!((shift.abs() - 1.).abs() < 1e-3, "shift {shift} texels");
    }

    #[test]
    fn low_sun_casts_no_shadows() {
        assert!(sun_casts_shadows([0., 0.5, 0.8]));
        assert!(!sun_casts_shadows([0.9, 0.02, 0.4]));
    }
}
