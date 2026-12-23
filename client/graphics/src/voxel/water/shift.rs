//! 换渲染原点时水面记录跟着挪，见 [`crate::origin`]。
use super::levels::Levels;
use glam::Vec2;

impl Levels {
    /// 区块坐标减去 `by`（x、z）；超出本地 `i32` 范围的区块直接丢弃。
    pub(in crate::voxel) fn shift(&mut self, by: [i64; 2]) {
        let moved = |k: [i32; 3]| -> Option<[i32; 3]> {
            Some([
                i32::try_from(i64::from(k[0]).checked_sub(by[0])?).ok()?,
                k[1],
                i32::try_from(i64::from(k[2]).checked_sub(by[1])?).ok()?,
            ])
        };
        let blocks = Vec2::new((by[0] * 16) as f32, (by[1] * 16) as f32);
        let mut next = std::collections::HashMap::new();
        let mut dropped = Vec::new();
        for (k, mut sheets) in std::mem::take(&mut self.sheets) {
            if let Some(nk) = moved(k) {
                for s in &mut sheets {
                    s.spread -= blocks * s.area;
                }
                next.insert(nk, sheets);
            } else {
                dropped.push((k, sheets));
            }
        }
        for (k, sheets) in dropped {
            self.sheets.insert(k, sheets);
            self.forget(&k);
        }
        self.sheets = next;
        self.known = self.known.iter().filter_map(|&k| moved(k)).collect();
        self.open.shift(by);
    }
}
