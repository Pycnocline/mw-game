//! 手臂和手：三段盒子。握点在手心，手臂沿 -Z 伸回拿东西的人。

use super::{push_box, Quad};

/// 手臂用到的贴图，按 `image` 编号：衣袖、手套、皮肤。
pub const ARM_IMAGES: [&str; 3] = ["sleeve", "glove", "skin"];

/// 粗细，格。
const WIDE: f32 = 0.125;
/// 衣袖、手腕、手各多长。
const SLEEVE: f32 = 0.34;
const WRIST: f32 = 0.05;
const HAND: f32 = 0.13;

/// 手臂，手的前端在握点前方一点，手心托着东西。
pub fn arm() -> Vec<Quad> {
    let mut out = Vec::with_capacity(18);
    let h = WIDE / 2.;
    let front = HAND * 0.45;
    let parts = [
        (front - HAND, front, h, 1),
        (front - HAND - WRIST, front - HAND, h * 0.86, 2),
        (
            front - HAND - WRIST - SLEEVE,
            front - HAND - WRIST,
            h * 1.14,
            0,
        ),
    ];
    for (from, to, half, image) in parts {
        let uvs = std::array::from_fn(|_| [0., 0., 1., 1.]);
        push_box(
            &mut out,
            [-half, -WIDE, from],
            [half, -WIDE + 2. * half, to],
            [image; 6],
            uvs,
        );
    }
    out
}
