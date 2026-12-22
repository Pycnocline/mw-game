//! 楼梯八个变体的盒子。

use crate::state::Aabb;

pub(crate) fn stair_boxes(i: u8) -> Vec<Aabb> {
    let (top, facing) = (i >= 4, i % 4);
    let (lo, hi) = if top { (16, 32) } else { (0, 16) };
    let step = match facing {
        0 => ([0, 0], [32, 16]),
        1 => ([16, 0], [32, 32]),
        2 => ([0, 16], [32, 32]),
        _ => ([0, 0], [16, 32]),
    };
    let (ulo, uhi) = if top { (0, 16) } else { (16, 32) };
    vec![
        Aabb::new([0, lo, 0], [32, hi, 32]),
        Aabb::new([step.0[0], ulo, step.0[1]], [step.1[0], uhi, step.1[1]]),
    ]
}
