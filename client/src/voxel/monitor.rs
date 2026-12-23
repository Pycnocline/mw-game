//! 监控屏的几何：屏上画面贴在哪、探头从哪看、整幅画面裁哪一块给哪块屏。只有数学，不碰显卡。
//!
//! 朝向按方块状态：0 北（-z）、1 东（+x）、2 南（+z）、3 西（-x）；探头另有 4 上、5 下。

use glam::Vec3;

/// 画面贴图的宽高比。
pub const ASPECT: f32 = 16. / 9.;
/// 探头画面的垂直视野，弧度。
pub const FOVY: f32 = 1.22;
/// 同时最多画几路探头。
pub const MAX_FEEDS: usize = 4;
/// 离屏这么远（格）以内才画它的画面。
pub const REACH: f32 = 48.;
/// 每块屏四周露出的边框，格。
const BEZEL: f32 = 1. / 16.;
/// 画面比屏面凸出的量，格。
const LIFT: f32 = 0.004;

/// 格子相对渲染原点 `origin`（世界 x、z）的坐标。先做整数相减，远处也不丢精度。
fn local(cell: [i32; 3], origin: [i64; 2]) -> Vec3 {
    let [x, y, z] = cell;
    Vec3::new(
        (i64::from(x) - origin[0]) as f32,
        y as f32,
        (i64::from(z) - origin[1]) as f32,
    )
}

/// 一块正在放探头画面的屏。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// 屏那一格。
    pub cell: [i32; 3],
    /// 屏的前面朝向 0..=3。
    pub face: u8,
    /// 在整幅画面里的列、行、总列数、总行数（从左上数）。
    pub tile: [u8; 4],
    /// 探头位置。
    pub camera: [i32; 3],
    /// 探头朝向 0..=5。
    pub look: u8,
    /// 探头视距，格。
    pub range: u8,
    /// 探头有电。否则屏上是没有信号。
    pub live: bool,
}

/// 一路画面：同一探头的所有屏共用。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Feed {
    /// 探头位置。
    pub camera: [i32; 3],
    /// 探头朝向。
    pub look: u8,
    /// 视距，格。
    pub range: u8,
}

impl Feed {
    /// 镜头的位置（探头前脸外一点，相对 `origin`）、朝向和上方。
    pub fn lens(&self, origin: [i64; 2]) -> (Vec3, Vec3, Vec3) {
        let forward = direction(self.look);
        let eye = local(self.camera, origin) + Vec3::splat(0.5) + forward * 0.52;
        let up = match self.look {
            4 => Vec3::Z,
            5 => Vec3::NEG_Z,
            _ => Vec3::Y,
        };
        (eye, forward, up)
    }
}

/// 朝向对应的单位向量。
pub fn direction(look: u8) -> Vec3 {
    [
        Vec3::NEG_Z,
        Vec3::X,
        Vec3::Z,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
    ][usize::from(look % 6)]
}

impl Monitor {
    /// 这块屏放的那一路；没电时为 `None`。
    pub fn feed(&self) -> Option<Feed> {
        self.live.then_some(Feed {
            camera: self.camera,
            look: self.look,
            range: self.range,
        })
    }

    /// 画面的四个角：左上、右上、左下、右下（站在屏前看），世界坐标减去 `origin`。
    pub fn corners(&self, origin: [i64; 2]) -> [Vec3; 4] {
        let normal = direction(self.face % 4);
        let right = Vec3::Y.cross(normal);
        let middle = local(self.cell, origin) + Vec3::splat(0.5) + normal * (0.5 + LIFT);
        let half = 0.5 - BEZEL;
        let (r, u) = (right * half, Vec3::Y * half);
        [
            middle - r + u,
            middle + r + u,
            middle - r - u,
            middle + r - u,
        ]
    }

    /// 画面贴图上取哪一块 `[左, 上, 右, 下]`。整面墙居中裁成不拉伸的一幅，边框处的画面连续。
    pub fn uv(&self) -> [f32; 4] {
        let [col, row, cols, rows] = self.tile.map(f32::from);
        let wall = cols / rows;
        let (w, h) = if wall > ASPECT {
            (1., ASPECT / wall)
        } else {
            (wall / ASPECT, 1.)
        };
        let at = |x: f32, y: f32| [(1. - w) * 0.5 + w * x / cols, (1. - h) * 0.5 + h * y / rows];
        let [left, top] = at(col + BEZEL, row + BEZEL);
        let [right, bottom] = at(col + 1. - BEZEL, row + 1. - BEZEL);
        [left, top, right, bottom]
    }

    /// 离 `eye` 多远。`eye` 与 `origin` 同 [`Monitor::corners`]。
    fn distance(&self, eye: Vec3, origin: [i64; 2]) -> f32 {
        eye.distance(local(self.cell, origin) + Vec3::splat(0.5))
    }

    /// `eye`（相对 `origin`）在屏的正面一侧且够近。
    pub fn seen_from(&self, eye: Vec3, origin: [i64; 2]) -> bool {
        let normal = direction(self.face % 4);
        let face = local(self.cell, origin) + Vec3::splat(0.5) + normal * 0.5;
        (eye - face).dot(normal) > 0. && self.distance(eye, origin) <= REACH
    }
}

/// 这一帧要画哪几路：看得见的屏里最近的几个不同探头。
pub fn feeds(monitors: &[Monitor], eye: Vec3, origin: [i64; 2]) -> Vec<Feed> {
    let mut near: Vec<(f32, Feed)> = monitors
        .iter()
        .filter(|m| m.seen_from(eye, origin))
        .filter_map(|m| Some((m.distance(eye, origin), m.feed()?)))
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Feed> = Vec::new();
    for (_, feed) in near {
        if out.len() < MAX_FEEDS && !out.contains(&feed) {
            out.push(feed);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(cell: [i32; 3], tile: [u8; 4]) -> Monitor {
        Monitor {
            cell,
            face: 2,
            tile,
            camera: [0; 3],
            look: 0,
            range: 16,
            live: true,
        }
    }

    #[test]
    fn corners_sit_just_in_front_of_the_face_inside_the_bezel() {
        // 朝南的屏，站在南面往北看：左边是 -x。
        let [tl, tr, bl, _] = screen([10, 5, 3], [0, 0, 1, 1]).corners([8, 0]);
        assert_eq!(tl, Vec3::new(2.0625, 5.9375, 4.004));
        assert_eq!(tr, Vec3::new(2.9375, 5.9375, 4.004));
        assert_eq!(bl, Vec3::new(2.0625, 5.0625, 4.004));
    }

    #[test]
    fn a_wall_crops_the_picture_without_stretching() {
        // 2×2 的墙是正方形，16:9 的画面左右各裁掉 7/32。
        let [left, top, right, bottom] = screen([0; 3], [0, 0, 2, 2]).uv();
        assert!((left - (0.21875 + 0.5625 / 32.)).abs() < 1e-6);
        assert!((top - 1. / 32.).abs() < 1e-6);
        assert!((right - (0.21875 + 0.5625 * 15. / 32.)).abs() < 1e-6);
        assert!((bottom - 15. / 32.).abs() < 1e-6);
    }

    #[test]
    fn only_near_front_screens_ask_for_distinct_feeds() {
        let eye = Vec3::new(0.5, 0.5, 5.);
        let mut many: Vec<Monitor> = (0..6)
            .map(|i| Monitor {
                camera: [i, 9, 9],
                ..screen([i, 0, 0], [0, 0, 1, 1])
            })
            .collect();
        many.push(many[0]);
        many.push(screen([0, 0, 9], [0, 0, 1, 1])); // 背对着
        many.push(screen([0, 0, -80], [0, 0, 1, 1])); // 太远
        let got = feeds(&many, eye, [0; 2]);
        assert_eq!(got.len(), MAX_FEEDS);
        assert_eq!(got[0].camera, [0, 9, 9]);
    }
}
