//! 视野盒：探头正前方一个按深度分层的长方体，最大 32 × 32 × 16 格。
//!
//! 格子序号按“深度、横向、纵向”排列：`序号 = (深度 * 宽 + 横向) * 高 + 纵向`。深度是主序，
//! 所以从尾部截掉的总是最远的部分。世界坐标 = [`Volume::origin`] + 深度×[`Volume::axes`]`[0]`
//! + 横向×`[1]` + 纵向×`[2]`。

use mw_coord::{coord, Coord};

/// 探头朝向，编号与 `mw-mod-camera` 的朝向一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// 北（-z）。
    North,
    /// 东（+x）。
    East,
    /// 南（+z）。
    South,
    /// 西（-x）。
    West,
    /// 上（+y）。
    Up,
    /// 下（-y）。
    Down,
}

impl Facing {
    /// 由编号 0–5 取朝向，超出范围返回 `None`。
    pub fn from_code(code: u8) -> Option<Self> {
        use Facing::*;
        [North, East, South, West, Up, Down]
            .get(usize::from(code))
            .copied()
    }

    /// 前、右、上三个单位向量。
    fn axes(self) -> [[i8; 3]; 3] {
        match self {
            Self::North => [[0, 0, -1], [1, 0, 0], [0, 1, 0]],
            Self::East => [[1, 0, 0], [0, 0, 1], [0, 1, 0]],
            Self::South => [[0, 0, 1], [-1, 0, 0], [0, 1, 0]],
            Self::West => [[-1, 0, 0], [0, 0, -1], [0, 1, 0]],
            Self::Up => [[0, 1, 0], [1, 0, 0], [0, 0, 1]],
            Self::Down => [[0, -1, 0], [1, 0, 0], [0, 0, -1]],
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }
}

/// 视野盒。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    /// 第 0 格（最近一层、最左、最下）的世界坐标。
    pub origin: [Coord; 3],
    /// 深度、横向、纵向三个方向的单位向量。
    pub axes: [[i8; 3]; 3],
    /// 深度、宽、高（格）。
    pub size: [u8; 3],
}

impl Volume {
    /// 位于 `pos`、朝向 `facing`、视距 `range` 格的探头的视野。
    ///
    /// 视野从探头正前方一格开始，宽与视距相同并以探头为中心，纵向（世界的 y）最多 16 格。
    /// 视距超过 32 按 32 算。
    pub fn new(pos: [Coord; 3], facing: Facing, range: u8) -> Self {
        let range = range.clamp(1, 32);
        let low = range.min(16);
        let size = if facing.vertical() {
            [low, range, range]
        } else {
            [range, range, low]
        };
        let axes = facing.axes();
        let shift = [1, -i32::from(size[1] / 2), -i32::from(size[2] / 2)];
        let mut origin = pos;
        for (axis, n) in axes.iter().zip(shift) {
            for (o, &a) in origin.iter_mut().zip(axis) {
                *o = o.saturating_add(coord(i32::from(a) * n));
            }
        }
        Self { origin, axes, size }
    }

    /// 格子总数。
    pub fn cells(&self) -> usize {
        self.size.iter().map(|&n| usize::from(n)).product()
    }

    /// 序号对应的世界坐标；序号须小于 [`Volume::cells`]。
    pub fn position(&self, index: usize) -> [Coord; 3] {
        let [_, w, h] = self.size.map(usize::from);
        let local = [index / (w * h), index / h % w, index % h];
        let mut at = self.origin;
        for (axis, n) in self.axes.iter().zip(local) {
            for (o, &a) in at.iter_mut().zip(axis) {
                *o = o.saturating_add(coord(i32::from(a) * n as i32));
            }
        }
        at
    }

    /// 世界坐标对应的序号；在视野外返回 `None`。
    pub fn index(&self, pos: [Coord; 3]) -> Option<usize> {
        let mut local = [0usize; 3];
        for ((out, axis), &len) in local.iter_mut().zip(&self.axes).zip(&self.size) {
            let n: i64 = (0..3)
                .map(|i| (i64::from(pos[i]) - i64::from(self.origin[i])) * i64::from(axis[i]))
                .sum();
            *out = usize::try_from(n).ok().filter(|&n| n < usize::from(len))?;
        }
        let [_, w, h] = self.size.map(usize::from);
        Some((local[0] * w + local[1]) * h + local[2])
    }
}
