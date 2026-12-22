//! 砂床的小格子。

/// 砂床宽，格。
pub const W: u8 = 30;
/// 砂床高，格。
pub const H: u8 = 16;
/// 砂床上的一格：（从左数，从上数）。
pub type Cell = (u8, u8);
/// 坩埚浇口所在的格，一直是通的。
pub const SPOUT: Cell = (0, 8);

/// 挖开的格，每行一个位图。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cut {
    rows: [u32; H as usize],
}

impl Cut {
    /// 这一格挖开了没有；界外算没挖。
    pub fn get(&self, (x, y): Cell) -> bool {
        x < W && y < H && (self.rows[usize::from(y)] >> x) & 1 == 1
    }

    /// 设一格，返回是否有变化；界外不动。
    pub(crate) fn set(&mut self, cell: Cell, open: bool) -> bool {
        let (x, y) = cell;
        if x >= W || y >= H || self.get(cell) == open {
            return false;
        }
        self.rows[usize::from(y)] ^= 1 << x;
        true
    }

    /// 挖开了几格。
    pub fn count(&self) -> u32 {
        self.rows.iter().map(|r| r.count_ones()).sum()
    }

    pub(crate) fn rows(&self) -> &[u32] {
        &self.rows
    }
}
