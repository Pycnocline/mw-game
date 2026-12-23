//! 由逐格清单一次建成区块。

use super::{bits_for, Cells, Chunk, Packed};
use crate::block::{BlockId, AIR};
use crate::coords::CHUNK_VOLUME;
use std::sync::Arc;

impl Chunk {
    /// 按线性下标给出的整块方块建一个区块，与从空区块起逐格 [`Chunk::set`] 的结果完全相同
    /// （含调色板次序与修订号），但位宽只定一次，不逐格查调色板。
    ///
    /// # Panics
    ///
    /// `cells` 的长度不是 [`CHUNK_VOLUME`] 时。
    pub fn from_cells(cells: &[BlockId]) -> Self {
        assert_eq!(cells.len(), CHUNK_VOLUME, "一个区块的格数");
        let mut palette = vec![AIR];
        let mut counts = vec![0u32];
        // 相邻格多半相同，按连续段处理：一段只查一次调色板。
        let mut runs = Vec::new();
        for run in cells.chunk_by(|a, b| a == b) {
            let at = palette
                .iter()
                .position(|&b| b == run[0])
                .unwrap_or_else(|| {
                    palette.push(run[0]);
                    counts.push(0);
                    palette.len() - 1
                });
            counts[at] += run.len() as u32;
            runs.push((at, run.len()));
        }
        let revision = (CHUNK_VOLUME as u32 - counts[0]).into();
        let data = (palette.len() > 1).then(|| {
            let mut data = Packed::new(bits_for(palette.len()));
            let mut i = 0;
            for (at, len) in runs {
                // 新建的数据全是 0 号，空气段不用写。
                if at != 0 {
                    (i..i + len).for_each(|i| data.set(i, at));
                }
                i += len;
            }
            Arc::new(Cells::Packed(data))
        });
        Self {
            palette,
            counts,
            data,
            revision,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::LocalPos;

    #[test]
    fn matches_setting_every_cell_in_order() {
        for kinds in [1usize, 2, 3, 5, 17, 300] {
            for shift in [0usize, 1] {
                for run in [1usize, 7, 64] {
                    let cells: Vec<BlockId> = (0..CHUNK_VOLUME)
                        .map(|i| BlockId(((i / run * 31) % kinds + shift) as u32))
                        .collect();
                    let mut slow = Chunk::default();
                    for (i, &id) in cells.iter().enumerate() {
                        slow.set(LocalPos::from_index(i), id);
                    }
                    assert_eq!(Chunk::from_cells(&cells), slow, "{kinds} {shift} {run}");
                }
            }
        }
    }
}
