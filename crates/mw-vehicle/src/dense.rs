//! 格子按包围盒铺开成数组，整辆扫一遍时查邻格不用逐格翻有序表。
use crate::cell::{Cell3, Part, DIRS};
use crate::grid::Grid;

/// 有方块。
const FULL: u8 = 1;
/// 挡水、参与碰撞。
const SOLID: u8 = 2;
/// 气囊布。
const CLOTH: u8 = 4;

/// 包围盒外面留了一圈空格，所以有方块的格子往任何方向走一步都还在数组里。
pub(crate) struct Dense {
    lo: Cell3,
    size: [usize; 3],
    cells: Vec<u8>,
}

impl Dense {
    /// 空格子返回 `None`。
    pub fn new(grid: &Grid) -> Option<Self> {
        let (lo, hi) = grid.bounds()?;
        let size: [usize; 3] = std::array::from_fn(|i| (hi[i] - lo[i] + 3) as usize);
        let mut d = Self {
            lo: lo.map(|v| v - 1),
            size,
            cells: vec![0; size.iter().product()],
        };
        for (c, cell) in grid.iter() {
            let mut kind = FULL;
            if cell.solid {
                kind |= SOLID;
            }
            if cell.part == Part::Envelope {
                kind |= CLOTH;
            }
            let i = d.slot(c);
            d.cells[i] = kind;
        }
        Some(d)
    }

    /// 数组多长。
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 往 `d` 走一步，序号差多少。`d` 的各分量在 -1 到 1 之间。
    pub fn stride(&self, d: Cell3) -> isize {
        let [_, y, z] = self.size.map(|v| v as isize);
        (d[0] as isize * y + d[1] as isize) * z + d[2] as isize
    }

    /// 六个朝向各自的序号差，顺序与 [`DIRS`] 一致。
    pub fn strides(&self) -> [isize; 6] {
        DIRS.map(|d| self.stride(d))
    }

    /// 数组里的格子的序号。
    pub fn slot(&self, c: Cell3) -> usize {
        let v: [usize; 3] = std::array::from_fn(|i| (c[i] - self.lo[i]) as usize);
        (v[0] * self.size[1] + v[1]) * self.size[2] + v[2]
    }

    /// 序号对应的格子。
    pub fn at(&self, i: usize) -> Cell3 {
        let (r, z) = (i / self.size[2], i % self.size[2]);
        let v = [r / self.size[1], r % self.size[1], z];
        std::array::from_fn(|k| v[k] as i32 + self.lo[k])
    }

    /// 这一格在不在数组里。
    pub fn inside(&self, c: Cell3) -> bool {
        (0..3).all(|i| c[i] >= self.lo[i] && ((c[i] - self.lo[i]) as usize) < self.size[i])
    }

    pub fn full(&self, i: usize) -> bool {
        self.cells[i] & FULL != 0
    }

    pub fn solid(&self, i: usize) -> bool {
        self.cells[i] & SOLID != 0
    }

    pub fn cloth(&self, i: usize) -> bool {
        self.cells[i] & CLOTH != 0
    }
}
