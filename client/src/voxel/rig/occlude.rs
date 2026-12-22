//! 机身内部的明暗：缝隙和墙角压暗，被别的实体完全贴住的面不出。

use super::{Form, Group};
use glam::Vec3;

/// 离面多远取样，造型单位。
const REACH: f32 = 0.9;

/// 静止实体的占位，只认没有转角的方盒；圆筒按内接方盒算。
pub(super) struct Around {
    boxes: Vec<[f32; 6]>,
}

impl Around {
    pub fn of<'a>(groups: impl Iterator<Item = &'a Group>) -> Self {
        let solids = groups.flat_map(|g| &g.solids).filter(|s| s.turn.is_none());
        let boxes = solids
            .filter_map(|s| match s.form {
                Form::Box(b) => Some(b),
                Form::Drum(d) if d.hollow > 0. => None,
                Form::Drum(d) => {
                    let (axis, r) = (d.axis.unit(), d.radius * 0.7);
                    let lo = Vec3::from(d.at) * (Vec3::ONE - axis) - (Vec3::ONE - axis) * r;
                    let hi = Vec3::from(d.at) * (Vec3::ONE - axis) + (Vec3::ONE - axis) * r;
                    let (lo, hi) = (lo + axis * d.span[0], hi + axis * d.span[1]);
                    Some([lo.x, lo.y, lo.z, hi.x, hi.y, hi.z])
                }
            })
            .collect();
        Self { boxes }
    }

    fn filled(&self, p: Vec3) -> bool {
        // 机器总站在地上。
        p.y < 0.
            || self
                .boxes
                .iter()
                .any(|b| (0..3).all(|k| p[k] > b[k] && p[k] < b[k + 3]))
    }

    /// 面上一点的遮蔽档位 0..=3。
    pub fn shade(&self, p: Vec3, n: Vec3, r: Vec3, u: Vec3) -> u8 {
        let lift = p + n * REACH;
        let hits = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .filter(|(a, b)| self.filled(lift + (r * *a + u * *b) * REACH))
            .count();
        hits.min(3) as u8
    }

    /// 整块矩形面都贴在某个实体里。
    pub fn covers(&self, corners: [Vec3; 4], n: Vec3) -> bool {
        self.boxes.iter().any(|b| {
            corners.iter().all(|c| {
                let p = *c + n * 0.02;
                (0..3).all(|k| p[k] > b[k] - 0.011 && p[k] < b[k + 3] + 0.011)
            })
        })
    }
}
