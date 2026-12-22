//! 远景数据：一张正方形高度场和颜色，以及逐级取最大值的缩小层。

/// 一边的格数。
pub const SIZE: usize = 1024;
/// 一格的边长（方块）。
pub const CELL: i32 = 4;
/// 缩小层数：1024 缩到 1。
pub const LEVELS: u32 = 11;
/// 从中心到边缘的距离（方块）。
pub const REACH: f32 = (SIZE as i32 * CELL / 2) as f32;

/// 一整片远景。`heights` 和 `colors` 都按 `x + z * SIZE` 排列。
pub struct Field {
    /// 第 0 格西北角的世界坐标（方块）。
    pub origin: [i32; 2],
    /// 每格顶面的世界高度。
    pub heights: Vec<f32>,
    /// 每格顶面的颜色（显示编码的 RGBA）。
    pub colors: Vec<[u8; 4]>,
}

impl Field {
    /// 以 `center` 附近为中心、对齐到格子的原点。
    pub fn origin_around(center: [i32; 2]) -> [i32; 2] {
        center.map(|v| v.div_euclid(CELL) * CELL - SIZE as i32 / 2 * CELL)
    }

    /// 按 `column` 逐格取样。`column` 收到格子中心的世界坐标，返回顶面高度和颜色。
    pub fn build(origin: [i32; 2], column: impl Fn(i32, i32) -> (f32, [u8; 4])) -> Self {
        let mut heights = Vec::with_capacity(SIZE * SIZE);
        let mut colors = Vec::with_capacity(SIZE * SIZE);
        for z in 0..SIZE as i32 {
            for x in 0..SIZE as i32 {
                let at = |o: i32, i: i32| o + i * CELL + CELL / 2;
                let (h, c) = column(at(origin[0], x), at(origin[1], z));
                heights.push(h);
                colors.push(c);
            }
        }
        Self {
            origin,
            heights,
            colors,
        }
    }
}

/// 下一级：每 2×2 取最大值，保证上层不低于它盖住的任何一格。
pub fn halve(level: &[f32], side: usize) -> Vec<f32> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for z in 0..half {
        for x in 0..half {
            let i = z * 2 * side + x * 2;
            let top = level[i].max(level[i + 1]);
            out.push(top.max(level[i + side]).max(level[i + side + 1]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarser_levels_never_hide_a_peak() {
        let level = [
            1., 2., 3., 9., 0., 0., 0., 0., 5., 0., 0., 0., 0., 0., 0., 7.,
        ];
        let next = halve(&level, 4);
        assert_eq!(next, [2., 9., 5., 7.]);
        assert_eq!(halve(&next, 2), [9.]);
    }

    #[test]
    fn origin_is_aligned_and_centered() {
        assert_eq!(Field::origin_around([5, -5]), [-2044, -2056]);
    }
}
