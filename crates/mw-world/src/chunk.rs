//! 区块存储：调色板加定宽位压缩。整块同一方块时不占数据数组。
//! 近期没有写入的区块可以收拢（[`Chunk::condense`]）：相同的行只存一份，读法不变，写入时自动展开。
pub mod archive;
mod build;
mod cells;

use cells::{Cells, Packed};
use std::sync::Arc;

use crate::block::{BlockId, AIR};
use crate::coords::{LocalPos, CHUNK_VOLUME};

/// 一个 16³ 区块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// 调色板，下标 0 起为出现过的方块。
    palette: Vec<BlockId>,
    /// 各调色板项当前的方块数。
    counts: Vec<u32>,
    /// 只有一种方块时为 `None`；克隆只增加引用计数，写入时按需复制。
    data: Option<Arc<Cells>>,
    revision: u64,
}

impl Default for Chunk {
    fn default() -> Self {
        Self::filled(AIR)
    }
}

fn bits_for(entries: usize) -> u32 {
    match entries {
        0..=2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=256 => 8,
        _ => 16,
    }
}

impl Chunk {
    /// 整块填同一种方块。
    pub fn filled(id: BlockId) -> Self {
        Self {
            palette: vec![id],
            counts: vec![CHUNK_VOLUME as u32],
            data: None,
            revision: 0,
        }
    }

    /// 读取区块内局部位置 `p` 的方块编号。
    #[inline]
    pub fn get(&self, p: LocalPos) -> BlockId {
        match self.data.as_deref() {
            None => self.palette[0],
            Some(d) => self.palette[d.get(p.index())],
        }
    }

    /// 写入方块，返回旧值。内容未变时不增加修订号。
    pub fn set(&mut self, p: LocalPos, id: BlockId) -> BlockId {
        let i = p.index();
        // 升位宽不改变已有下标，旧下标读一次就够。
        let old_idx = self.palette_index(i);
        let old = self.palette[old_idx];
        if old == id {
            return old;
        }
        let new_idx = self.index_of(id);
        let data = self.data.as_mut().expect("调色板多于一项时必有数据");
        Arc::make_mut(data).writable().set(i, new_idx);
        self.counts[old_idx] -= 1;
        self.counts[new_idx] += 1;
        self.revision += 1;
        old
    }

    /// 查找或加入调色板项，必要时升位宽。
    fn index_of(&mut self, id: BlockId) -> usize {
        if let Some(i) = self.palette.iter().position(|&b| b == id) {
            return i;
        }
        self.palette.push(id);
        self.counts.push(0);
        let need = bits_for(self.palette.len());
        match &mut self.data {
            None => self.data = Some(Arc::new(Cells::Packed(Packed::new(need)))),
            Some(d) if d.bits() < need => {
                let mut bigger = Packed::new(need);
                (0..CHUNK_VOLUME).for_each(|i| bigger.set(i, d.get(i)));
                *d = Arc::new(Cells::Packed(bigger));
            }
            _ => {}
        }
        self.palette.len() - 1
    }

    /// 删去已无方块的调色板项，能收缩时降位宽或回到单一方块。
    pub fn compact(&mut self) {
        if self.counts.iter().all(|&c| c > 0) {
            return;
        }
        let keep: Vec<usize> = (0..self.palette.len())
            .filter(|&i| self.counts[i] > 0)
            .collect();
        let mut remap = vec![0usize; self.palette.len()];
        keep.iter().enumerate().for_each(|(n, &i)| remap[i] = n);
        let old = self.data.take().expect("有空项说明不止一种方块");
        let palette: Vec<BlockId> = keep.iter().map(|&i| self.palette[i]).collect();
        let counts: Vec<u32> = keep.iter().map(|&i| self.counts[i]).collect();
        if palette.len() > 1 {
            let mut data = Packed::new(bits_for(palette.len()));
            (0..CHUNK_VOLUME).for_each(|i| data.set(i, remap[old.get(i)]));
            self.data = Some(Arc::new(Cells::Packed(data)));
        }
        self.palette = palette;
        self.counts = counts;
    }

    /// 收拢逐格数据：相同的行只存一份，返回是否有变化。内容、修订号和读法都不变，
    /// 下次写入时自动展开。省不下空间的区块保持原样。
    pub fn condense(&mut self) -> bool {
        if let Some(d) = &mut self.data {
            if let Some(c) = d.condensed() {
                *d = Arc::new(c);
                return true;
            }
        }
        false
    }

    /// 逐格数据当前是否为收拢形式。
    pub fn is_condensed(&self) -> bool {
        matches!(self.data.as_deref(), Some(Cells::Condensed(_)))
    }

    /// 第 `r` 行（`y * 16 + z`）各格在调色板里的位置，按 x 升序。
    pub(crate) fn palette_row(&self, r: usize) -> [u16; 16] {
        self.data.as_deref().map_or([0; 16], |d| d.decode_row(r))
    }

    /// 第 `r` 行有没有方块在调色板里的位置属于 `wanted`。比解开整行快得多，适合找稀少的方块。
    pub(crate) fn row_has(&self, r: usize, wanted: &[usize]) -> bool {
        match self.data.as_deref() {
            Some(d) => d.row_has(r, wanted),
            None => wanted.contains(&0),
        }
    }

    /// 按线性下标升序，对与 `now` 方块不同的每一格调用 `f(下标, 本区块的方块, now 的方块)`。
    /// 两边位宽与调色板前段一致时（只编辑过几格的常见情形）整行整行地跳过相同内容。
    pub fn differences(&self, now: &Chunk, mut f: impl FnMut(usize, BlockId, BlockId)) {
        let same_codes = self.palette.iter().zip(&now.palette).all(|(a, b)| a == b);
        for r in 0..CHUNK_VOLUME / 16 {
            if let (true, Some(a), Some(b)) =
                (same_codes, self.data.as_deref(), now.data.as_deref())
            {
                if a.bits() == b.bits() && a.row(r) == b.row(r) {
                    continue;
                }
            }
            let (a, b) = (self.palette_row(r), now.palette_row(r));
            for x in 0..16 {
                let (old, new) = (self.palette[a[x] as usize], now.palette[b[x] as usize]);
                if old != new {
                    f(r * 16 + x, old, new);
                }
            }
        }
    }

    /// 调色板：区块里出现过的方块（可能含已无方块的旧项，用 [`Chunk::compact`] 清理）。
    pub fn palette(&self) -> &[BlockId] {
        &self.palette
    }

    /// 区块里现有的各种方块，不含调色板里已无方块的旧项。
    pub fn present(&self) -> impl Iterator<Item = BlockId> + '_ {
        let live = self.palette.iter().zip(&self.counts);
        live.filter(|(_, &n)| n > 0).map(|(&b, _)| b)
    }

    /// 同 [`Chunk::present`]，并给出各方块在调色板里的位置。
    pub(crate) fn present_indexed(&self) -> impl Iterator<Item = (usize, BlockId)> + '_ {
        let all = self.palette.iter().zip(&self.counts).enumerate();
        all.filter(|(_, (_, &n))| n > 0).map(|(i, (&b, _))| (i, b))
    }

    /// 线性下标 `i` 的方块在调色板里的位置。整块同一方块时恒为 0。
    #[inline]
    pub fn palette_index(&self, i: usize) -> usize {
        self.data.as_deref().map_or(0, |d| d.get(i))
    }

    /// 把区块里的方块编号逐个换成 `f(旧编号)`，只改调色板，不触碰逐格数据（`f` 把两个编号并成一个时才重建）。
    /// 读档时用来把存档编号换成当前注册表的编号。
    pub fn remap_blocks(&mut self, f: impl Fn(BlockId) -> BlockId) {
        let new: Vec<BlockId> = self.palette.iter().map(|&b| f(b)).collect();
        let mut seen = std::collections::HashSet::new();
        if new.iter().all(|b| seen.insert(*b)) {
            self.palette = new;
            return;
        }
        let cells: Vec<BlockId> = (0..CHUNK_VOLUME)
            .map(|i| new[self.palette_index(i)])
            .collect();
        *self = Chunk::filled(cells[0]);
        for (i, id) in cells.into_iter().enumerate() {
            self.set(LocalPos::from_index(i), id);
        }
        self.compact();
    }

    /// 内容修订号，每次实际改动加一。
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// 整块是同一种方块时返回它。
    pub fn uniform(&self) -> Option<BlockId> {
        (self.data.is_none()).then(|| self.palette[0])
    }

    /// 是否全为空气。
    pub fn is_empty(&self) -> bool {
        self.counts
            .iter()
            .zip(&self.palette)
            .all(|(&c, &b)| c == 0 || b == AIR)
    }

    /// 非空气方块数。
    pub fn non_air(&self) -> usize {
        self.palette
            .iter()
            .zip(&self.counts)
            .filter(|(&b, _)| b != AIR)
            .map(|(_, &c)| c as usize)
            .sum()
    }

    /// 内存占用的粗略字节数，供监控使用（共享的逐格数据按每个区块各计一份）。
    pub fn heap_bytes(&self) -> usize {
        self.palette.len() * 6 + self.data.as_deref().map_or(0, Cells::heap_bytes)
    }

    /// 按线性下标顺序给出全部方块。
    pub fn iter(&self) -> impl Iterator<Item = (LocalPos, BlockId)> + '_ {
        (0..CHUNK_VOLUME).map(|i| {
            let p = LocalPos::from_index(i);
            (p, self.get(p))
        })
    }

    #[cfg(test)]
    fn shares_cells_with(&self, other: &Self) -> bool {
        match (&self.data, &other.data) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

#[cfg(test)]
mod cow_tests;
