//! 区块存储：调色板加定宽位压缩。整块同一方块时不占数据数组。
pub mod archive;

use crate::block::{BlockId, AIR};
use crate::coords::{LocalPos, CHUNK_VOLUME};

/// 每项占 1、2、4、8 或 16 位的压缩数组，项不跨字。
#[derive(Clone, Debug, PartialEq, Eq)]
struct Packed {
    bits: u32,
    words: Vec<u64>,
}

impl Packed {
    fn new(bits: u32) -> Self {
        let per_word = 64 / bits as usize;
        Self {
            bits,
            words: vec![0; CHUNK_VOLUME.div_ceil(per_word)],
        }
    }

    fn get(&self, i: usize) -> usize {
        let per_word = 64 / self.bits as usize;
        let shift = (i % per_word) as u32 * self.bits;
        ((self.words[i / per_word] >> shift) & ((1u64 << self.bits) - 1)) as usize
    }

    fn set(&mut self, i: usize, v: usize) {
        let per_word = 64 / self.bits as usize;
        let shift = (i % per_word) as u32 * self.bits;
        let mask = ((1u64 << self.bits) - 1) << shift;
        let w = &mut self.words[i / per_word];
        *w = (*w & !mask) | ((v as u64) << shift);
    }
}

/// 一个 16³ 区块。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// 调色板，下标 0 起为出现过的方块。
    palette: Vec<BlockId>,
    /// 各调色板项当前的方块数。
    counts: Vec<u32>,
    /// 只有一种方块时为 `None`。
    data: Option<Packed>,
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

    pub fn get(&self, p: LocalPos) -> BlockId {
        match &self.data {
            None => self.palette[0],
            Some(d) => self.palette[d.get(p.index())],
        }
    }

    /// 写入方块，返回旧值。内容未变时不增加修订号。
    pub fn set(&mut self, p: LocalPos, id: BlockId) -> BlockId {
        let old = self.get(p);
        if old == id {
            return old;
        }
        let new_idx = self.index_of(id);
        let i = p.index();
        let data = self.data.as_mut().expect("调色板多于一项时必有数据");
        let old_idx = data.get(i);
        data.set(i, new_idx);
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
            None => self.data = Some(Packed::new(need)),
            Some(d) if d.bits < need => {
                let mut bigger = Packed::new(need);
                (0..CHUNK_VOLUME).for_each(|i| bigger.set(i, d.get(i)));
                *d = bigger;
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
            self.data = Some(data);
        }
        self.palette = palette;
        self.counts = counts;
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

    /// 线性下标 `i` 的方块在调色板里的位置。整块同一方块时恒为 0。
    pub fn palette_index(&self, i: usize) -> usize {
        self.data.as_ref().map_or(0, |d| d.get(i))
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

    /// 内存占用的粗略字节数，供监控使用。
    pub fn heap_bytes(&self) -> usize {
        self.palette.len() * 6 + self.data.as_ref().map_or(0, |d| d.words.len() * 8)
    }

    /// 按线性下标顺序给出全部方块。
    pub fn iter(&self) -> impl Iterator<Item = (LocalPos, BlockId)> + '_ {
        (0..CHUNK_VOLUME).map(|i| {
            let p = LocalPos::from_index(i);
            (p, self.get(p))
        })
    }
}
