//! 换渲染原点时水面记录跟着挪，见 [`crate::origin`]。
use super::levels::Levels;

impl Levels {
    /// 区块坐标减去 `by`（x、z）。
    pub(in crate::voxel) fn shift(&mut self, by: [i32; 2]) {
        let moved = |k: [i32; 3]| [k[0] - by[0], k[1], k[2] - by[1]];
        self.sheets = std::mem::take(&mut self.sheets)
            .into_iter()
            .map(|(k, v)| (moved(k), v))
            .collect();
        self.known = self.known.iter().map(|&k| moved(k)).collect();
        self.open.shift(by);
    }
}
