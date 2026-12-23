//! 冲击波经过的一个区块：每格的阻力、收到过的最大强度和收到的时刻。

use crate::cell::{Cell, CellKind, ChunkCells};
use crate::Pos;
use mw_runtime::{coord, hash_bits, Coord};
use mw_world::CHUNK_VOLUME;

/// 相邻区块还没查过。
pub(crate) const UNKNOWN: u32 = u32::MAX;
/// 相邻区块没有加载。
pub(crate) const ABSENT: u32 = u32::MAX - 1;

/// 区块内线性下标：先 x，再 z，再 y，与 [`mw_world::LocalPos::index`] 相同。
pub(crate) fn index(p: Pos) -> usize {
    (((p[1] & 15) << 8) | ((p[2] & 15) << 4) | (p[0] & 15)) as usize
}

/// 线性下标对应的区块内坐标。
pub(crate) fn local(i: usize) -> [i32; 3] {
    let i = i as i32;
    [i & 15, i >> 8, (i >> 4) & 15]
}

/// 岩石里的弹坑边缘不该是光滑的球面：实心格的阻力按位置上下浮动四分之一。
/// 只看坐标，同一处每次都一样。
fn roughness(p: Pos) -> u32 {
    let mix = |v: Coord, k: u32| hash_bits(v).wrapping_mul(k);
    let mut h = mix(p[0], 0x9E37_79B1) ^ mix(p[1], 0x85EB_CA77) ^ mix(p[2], 0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    75 + (h ^ (h >> 12)) % 50
}

/// 波经过的一个区块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Page {
    pub(crate) chunk: Pos,
    /// 27 个方向的相邻页，懒查。
    pub(crate) links: [u32; 27],
    pub(crate) cells: Box<ChunkCells>,
    /// 按粗糙度折算后的阻力；炸不坏的格子为最大值。
    pub(crate) cost: Box<[u16; CHUNK_VOLUME]>,
    /// 收到过的最大剩余强度，0 为没有波及。
    pub(crate) best: Box<[u16; CHUNK_VOLUME]>,
    /// 最近一次强度变大是在波开始后的第几步。
    pub(crate) when: Box<[u16; CHUNK_VOLUME]>,
}

impl Page {
    pub(crate) fn new(chunk: Pos, cells: Box<ChunkCells>) -> Self {
        let mut cost = Box::new([0; CHUNK_VOLUME]);
        for (i, (c, cell)) in cost.iter_mut().zip(cells.iter()).enumerate() {
            let l = local(i);
            let at = [0, 1, 2].map(|a| chunk[a] * 16 + coord(l[a]));
            *c = match cell.kind {
                CellKind::Hard => u16::MAX,
                CellKind::Breakable => (u32::from(cell.resist) * roughness(at) / 100) as u16,
                CellKind::Open | CellKind::Charge => u16::from(cell.resist),
            };
        }
        Self {
            chunk,
            links: [UNKNOWN; 27],
            cells,
            cost,
            best: Box::new([0; CHUNK_VOLUME]),
            when: Box::new([0; CHUNK_VOLUME]),
        }
    }

    pub(crate) fn world(&self, i: usize) -> Pos {
        let l = local(i);
        [0, 1, 2].map(|a| self.chunk[a] * 16 + coord(l[a]))
    }

    /// 炸药已经起爆，这一格不再是炸药，阻力不变。
    pub(crate) fn spend(&mut self, i: usize) {
        self.cells[i] = Cell::AIR;
    }
}
