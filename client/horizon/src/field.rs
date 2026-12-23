//! 远景数据：一张正方形高度场和颜色，以及逐级取最大值的缩小层。

/// 一边的格数。
pub const SIZE: usize = 1024;
/// 一格的边长（方块）。
pub const CELL: i32 = 4;
/// 缩小层数：1024 缩到 1。
pub const LEVELS: u32 = 11;
/// 从中心到边缘的距离（方块）。
pub const REACH: f32 = (SIZE as i32 * CELL / 2) as f32;

/// 往四面各看多少格来数水面占几成，约等于近处水面看的三个区块。
const AROUND: usize = 14;

/// 一格远景。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// 顶面的世界高度。
    pub top: f32,
    /// 顶面的颜色（显示编码）；是水面时为水本身的颜色。
    pub color: [u8; 3],
    /// 顶面是水时，水下的样子。
    pub water: Option<Bed>,
}

/// 水面以下。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    /// 水有几格深。
    pub depth: u8,
    /// 水底的颜色（显示编码）。
    pub color: [u8; 3],
    /// 水色编号，与网格里的水色标志相同，0 到 3。
    pub tone: u8,
}

/// 一整片远景。各表都按 `x + z * SIZE` 排列。
pub struct Field {
    /// 第 0 格西北角的世界坐标（方块）。
    pub origin: [i64; 2],
    /// 每格顶面的世界高度。
    pub heights: Vec<f32>,
    /// 每格顶面的颜色（显示编码）。a 为 255 是陆地，0 是水面。
    pub colors: Vec<[u8; 4]>,
    /// 水底的颜色，a 是深度。陆地为 0。
    pub beds: Vec<[u8; 4]>,
    /// 四周的水：第 1 到 3 种水色各占几成，a 是水面占几成。
    pub waters: Vec<[u8; 4]>,
    /// 水面一共有多大（平方格）。
    pub wet: f32,
}

impl Field {
    /// 以 `center` 附近为中心、对齐到格子的原点。
    pub fn origin_around(center: [i64; 2]) -> [i64; 2] {
        let cell = i64::from(CELL);
        center.map(|v| v.div_euclid(cell) * cell - SIZE as i64 / 2 * cell)
    }

    /// 按 `column` 逐格取样，它收到格子中心的世界坐标。
    pub fn build(origin: [i64; 2], column: impl Fn(i64, i64) -> Cell) -> Self {
        let mut heights = Vec::with_capacity(SIZE * SIZE);
        let mut colors = Vec::with_capacity(SIZE * SIZE);
        let mut beds = Vec::with_capacity(SIZE * SIZE);
        let mut tones = Vec::with_capacity(SIZE * SIZE);
        let cell_span = i64::from(CELL);
        for z in 0..SIZE as i64 {
            for x in 0..SIZE as i64 {
                let at = |o: i64, i: i64| o + i * cell_span + cell_span / 2;
                let cell = column(at(origin[0], x), at(origin[1], z));
                let [r, g, b] = cell.color;
                heights.push(cell.top);
                colors.push([r, g, b, if cell.water.is_some() { 0 } else { 255 }]);
                beds.push(cell.water.map_or([0; 4], |w| {
                    let [r, g, b] = w.color;
                    [r, g, b, w.depth]
                }));
                tones.push(cell.water.map(|w| w.tone));
            }
        }
        Self {
            origin,
            heights,
            colors,
            beds,
            waters: waters_around(&tones, SIZE, AROUND),
            wet: tones.iter().flatten().count() as f32 * (CELL * CELL) as f32,
        }
    }
}

/// 每格四周 `around` 格以内的水，图外的不算。`tones` 是每格的水色编号，不是水的没有。
/// 给出第 1 到 3 种水色在水里各占几成，和水面一共占几成。
fn waters_around(tones: &[Option<u8>], side: usize, around: usize) -> Vec<[u8; 4]> {
    // 左上角到每格的累计数，多一行一列零。四种水色各数各的。
    let wide = side + 1;
    let mut sums = vec![[0u32; 4]; wide * wide];
    for z in 0..side {
        let mut row = [0; 4];
        for x in 0..side {
            if let Some(tone) = tones[z * side + x] {
                row[usize::from(tone & 3)] += 1;
            }
            let above = sums[z * wide + x + 1];
            sums[(z + 1) * wide + x + 1] = std::array::from_fn(|k| above[k] + row[k]);
        }
    }
    let span = |i: usize| (i.saturating_sub(around), (i + around + 1).min(side));
    let one = |i: usize| {
        let ((x0, x1), (z0, z1)) = (span(i % side), span(i / side));
        let at = |x: usize, z: usize| sums[z * wide + x];
        let [a, b, c, d] = [at(x1, z1), at(x0, z0), at(x0, z1), at(x1, z0)];
        let near: [u32; 4] = std::array::from_fn(|k| a[k] + b[k] - c[k] - d[k]);
        let wet: u32 = near.iter().sum();
        let part = |n: u32, of: usize| (n as f32 / of.max(1) as f32 * 255.).round() as u8;
        let [_, first, second, third] = near.map(|n| part(n, wet as usize));
        [first, second, third, part(wet, (x1 - x0) * (z1 - z0))]
    };
    (0..side * side).map(one).collect()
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
    fn a_river_counts_as_half_wet_and_a_sea_as_all_wet() {
        let river: Vec<_> = (0..32 * 32)
            .map(|i| (12..19).contains(&(i % 32)).then_some(2))
            .collect();
        let near = waters_around(&river, 32, 3);
        assert_eq!(near[10 * 32 + 15], [0, 255, 0, 255]);
        assert_eq!(near[10 * 32 + 12], [0, 255, 0, 146]);
        assert_eq!(near[10 * 32 + 2], [0; 4]);
        let sea: Vec<_> = (0..64).map(|i| Some((i % 8 / 4) as u8)).collect();
        let near = waters_around(&sea, 8, 3);
        assert!(near.iter().all(|n| n[3] == 255));
        assert!(near[0][0] == 0 && near[7][0] == 255);
        assert!((100..160).contains(&near[3][0]), "{:?}", near[3]);
    }

    #[test]
    fn origin_is_aligned_and_centered() {
        assert_eq!(Field::origin_around([5, -5]), [-2044, -2056]);
    }
}
