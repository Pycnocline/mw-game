//! 16×16 程序化像素风裂纹贴图退路，供未提供 `break_stage_0..9` 时使用。

use mw_scene::scene::crack::CRACK_STAGES;

const ARMS: [&[(i32, i32)]; 6] = [
    &[(7, 7), (6, 6), (5, 5), (4, 5), (3, 4), (2, 3), (1, 2)],
    &[(8, 7), (9, 6), (10, 5), (11, 5), (12, 4), (13, 3), (14, 2)],
    &[
        (8, 8),
        (9, 9),
        (10, 10),
        (10, 11),
        (11, 12),
        (12, 13),
        (13, 14),
    ],
    &[(7, 8), (6, 9), (5, 10), (4, 11), (3, 12), (2, 13), (1, 14)],
    &[(7, 6), (7, 5), (8, 4), (8, 3), (7, 2), (7, 1)],
    &[(8, 9), (8, 10), (7, 11), (7, 12), (8, 13), (8, 14)],
];

/// 生成 10 阶段 16×16 RGBA 像素风裂纹纹理，从中心附近逐级分叉向外扩展。
pub(super) fn layers() -> Vec<Vec<u8>> {
    let mut core = [false; 256];
    let mut out = Vec::with_capacity(CRACK_STAGES);
    for stage in 0..CRACK_STAGES {
        let reach = (stage * 2).div_ceil(3) + 1;
        for arm in ARMS.iter().take((stage / 2 + 2).min(ARMS.len())) {
            for &(x, y) in arm.iter().take(reach.min(arm.len())) {
                core[(y * 16 + x) as usize] = true;
            }
        }
        let mut px = vec![0u8; 16 * 16 * 4];
        for y in 0..16i32 {
            for x in 0..16i32 {
                let i = (y * 16 + x) as usize;
                let color = if core[i] {
                    [14, 16, 20, 232]
                } else if x > 0 && y > 0 && core[((y - 1) * 16 + x - 1) as usize] {
                    [220, 228, 238, 82]
                } else if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    (0..16).contains(&nx) && (0..16).contains(&ny) && core[(ny * 16 + nx) as usize]
                }) {
                    [22, 24, 30, 128]
                } else {
                    continue;
                };
                px[i * 4..i * 4 + 4].copy_from_slice(&color);
            }
        }
        out.push(px);
    }
    out
}
