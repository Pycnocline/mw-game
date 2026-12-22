//! 移动路线：第几帧在哪、朝哪，只由帧号决定，每次都一样。

use glam::Vec3;

pub(super) const FRAMES: usize = 240;
/// 每帧走多远。相当于 60 帧时每秒 6 格，比步行稍快。
const STEP: f32 = 0.1;

/// 相对路线起点的位置，和视线的偏航（弧度）。去程一半、回程一半，边走边左右看。
pub(super) fn at(frame: usize) -> (Vec3, f32) {
    let i = (frame % FRAMES) as f32;
    let half = FRAMES as f32 / 2.;
    let along = half - (i - half).abs();
    let turn = (i / FRAMES as f32 * std::f32::consts::TAU).sin() * 1.2;
    (Vec3::new(0., 0., -along * STEP), turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_is_a_smooth_closed_loop() {
        assert_eq!(at(0).0, Vec3::ZERO);
        for i in 0..FRAMES {
            let ((a, ya), (b, yb)) = (at(i), at(i + 1));
            assert!((a.distance(b) - STEP).abs() < 1e-4, "第 {i} 帧步长不对");
            assert!((ya - yb).abs() < 0.05, "第 {i} 帧转头太快");
        }
    }
}
