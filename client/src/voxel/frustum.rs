use glam::{Mat4, Vec3, Vec4};

/// Six clip planes extracted from a view-projection matrix (depth range 0..1).
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(m: Mat4) -> Self {
        let r = [m.row(0), m.row(1), m.row(2), m.row(3)];
        let raw = [
            r[3] + r[0],
            r[3] - r[0],
            r[3] + r[1],
            r[3] - r[1],
            r[2],
            r[3] - r[2],
        ];
        Self {
            planes: raw.map(|p| p / p.truncate().length().max(1e-12)),
        }
    }

    /// True when the box may be visible. Never reports a visible box as hidden.
    #[inline]
    pub fn intersects_aabb(&self, min: [f32; 3], max: [f32; 3]) -> bool {
        let (lo, hi) = (Vec3::from(min), Vec3::from(max));
        self.planes.iter().all(|p| {
            let n = p.truncate();
            let far = Vec3::select(n.cmpge(Vec3::ZERO), hi, lo);
            n.dot(far) + p.w >= 0.
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Frustum {
        let proj = Mat4::perspective_rh(1.2, 1.5, 0.1, 100.);
        let view = Mat4::look_to_rh(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        Frustum::from_view_proj(proj * view)
    }

    #[test]
    fn keeps_boxes_ahead_and_drops_the_rest() {
        let f = camera();
        assert!(f.intersects_aabb([-1., -1., -6.], [1., 1., -4.]));
        assert!(!f.intersects_aabb([-1., -1., 4.], [1., 1., 6.]), "behind");
        assert!(
            !f.intersects_aabb([-1., -1., -200.], [1., 1., -150.]),
            "beyond far plane"
        );
        assert!(
            !f.intersects_aabb([200., -1., -6.], [210., 1., -4.]),
            "far to the side"
        );
    }

    #[test]
    fn box_straddling_a_plane_is_kept() {
        assert!(camera().intersects_aabb([-50., -50., -50.], [50., 50., 50.]));
    }
}
