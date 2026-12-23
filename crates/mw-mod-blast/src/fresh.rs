//! 一次推进里已经炸掉的格子叠在宿主视图上。

use crate::cell::{BlastRead, Cell, ChunkCells};
use crate::page::index;
use crate::Pos;
use mw_world::CHUNK_VOLUME;
use std::collections::BTreeMap;

/// 宿主的视图叠上本次推进里已经炸掉的格子：后一步看得到前一步的结果，
/// 一次补算几步与分几次推进读到的世界相同。
pub(crate) struct Fresh<'a> {
    pub(crate) view: &'a dyn BlastRead,
    /// 每区块一张位图。
    pub(crate) gone: BTreeMap<Pos, Box<[u64; CHUNK_VOLUME / 64]>>,
}

impl Fresh<'_> {
    pub(crate) fn clear(&mut self, cells: &[Pos]) {
        for &p in cells {
            let bits = self.gone.entry(p.map(|v| v >> 4));
            let i = index(p);
            bits.or_insert_with(|| Box::new([0; CHUNK_VOLUME / 64]))[i / 64] |= 1 << (i % 64);
        }
    }
}

impl BlastRead for Fresh<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let gone = self.gone.get(&p.map(|v| v >> 4));
        let i = index(p);
        if gone.is_some_and(|bits| (bits[i / 64] >> (i % 64)) & 1 == 1) {
            return Some(Cell::AIR);
        }
        self.view.cell(p)
    }

    fn chunk(&self, chunk: Pos, out: &mut ChunkCells) -> bool {
        let loaded = self.view.chunk(chunk, out);
        if let Some(bits) = self.gone.get(&chunk) {
            for (i, cell) in out.iter_mut().enumerate() {
                if (bits[i / 64] >> (i % 64)) & 1 == 1 {
                    *cell = Cell::AIR;
                }
            }
        }
        loaded
    }
}
