//! 带边框的贴图按相邻方块开口：接缝处的边框擦掉，剩下的收细。
use crate::voxel::surface::Surface;
use mw_scene::voxel::finishes::JOINED_PREFIX;

/// `joined:<开口>:<方块>` 里的开口和方块名。开口的第 0 至 3 位是左、右、上、下边。
pub(super) fn parse(name: &str) -> Option<(u8, &str)> {
    let (open, block) = name.strip_prefix(JOINED_PREFIX)?.split_once(':')?;
    Some((open.parse().ok()?, block))
}

/// 颜色图和材质图一起改。
pub(super) fn open_frame(color: &mut Vec<u8>, surface: &mut Surface, size: u32, open: u8) {
    *color = reframed(color, size, open);
    if !surface.map.is_empty() {
        surface.map = reframed(&surface.map, size, open);
    }
}

/// 最外圈一格的十六分之一是边框，画出来只留一半宽；让出来的像素取里面一圈的。
fn reframed(px: &[u8], size: u32, open: u8) -> Vec<u8> {
    let (frame, line) = ((size / 16).max(1), (size / 32).max(1));
    let last = size - 1;
    let shut = |bit: u8, away: u32| open >> bit & 1 == 0 && away < line;
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = (i % size, i / size);
            let drawn = shut(0, x) || shut(1, last - x) || shut(2, y) || shut(3, last - y);
            let inner = |v: u32| v.clamp(frame, last - frame);
            let (x, y) = if drawn { (x, y) } else { (inner(x), inner(y)) };
            let at = ((y * size + x) * 4) as usize;
            [px[at], px[at + 1], px[at + 2], px[at + 3]]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 边框是 200，里面是 10；看改过以后哪些像素还是边框。
    fn frame(open: u8) -> Vec<bool> {
        let ring = |v: u32| !(2..30).contains(&v);
        let px: Vec<u8> = (0..32 * 32)
            .flat_map(|i| {
                [if ring(i % 32) || ring(i / 32) {
                    200
                } else {
                    10
                }; 4]
            })
            .collect();
        let out = reframed(&px, 32, open);
        out.chunks(4).map(|p| p[0] == 200).collect()
    }

    #[test]
    fn a_shut_frame_is_one_pixel_wide_all_round() {
        let f = frame(0);
        assert_eq!(f.iter().filter(|&&on| on).count(), 4 * 31);
        assert!(f[0] && f[31] && f[32 * 31] && !f[33]);
    }

    #[test]
    fn open_edges_lose_their_frame_and_the_others_run_to_the_corner() {
        assert!(!frame(15).contains(&true));
        let left_open = frame(1);
        assert!(!left_open[32 * 10], "左边开口");
        assert!(left_open[0] && left_open[32 * 10 + 31] && left_open[10]);
    }

    #[test]
    fn names_carry_the_open_edges_and_the_block() {
        assert_eq!(parse("joined:5:base:glass"), Some((5, "base:glass")));
        assert_eq!(parse("cover:base:grass"), None);
    }
}
