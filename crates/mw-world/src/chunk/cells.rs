//! 逐格调色板下标的两种存法：定宽位压缩（可写），以及按行去重的收拢形式（只读、更小）。

use crate::coords::CHUNK_VOLUME;
use crate::rows::{dedupe, RowIndex, ROW, ROWS};

/// 每项占 1、2、4、8 或 16 位的压缩数组，项不跨字。一行 16 格恰好占 `bits` 个字。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Packed {
    pub(super) bits: u32,
    words: Vec<u16>,
}

/// 第 `i` 项所在的字与字内位移。位宽整除 16，项不跨字，所以按总位数算即可，不用除法。
#[inline]
fn locate(i: usize, bits: usize) -> (usize, usize) {
    let at = i * bits;
    (at >> 4, at & 15)
}

/// 从一行的字里取第 `x` 格。
#[inline]
fn pick(row: &[u16], bits: usize, x: usize) -> usize {
    let (word, shift) = locate(x, bits);
    (row[word] as usize >> shift) & ((1 << bits) - 1)
}

impl Packed {
    pub(super) fn new(bits: u32) -> Self {
        Self {
            bits,
            words: vec![0; ROWS * bits as usize],
        }
    }

    #[inline]
    fn row(&self, r: usize) -> &[u16] {
        let n = self.bits as usize;
        &self.words[r * n..][..n]
    }

    /// 各行首尾相接，整块当成一长行读，不必先切出所在的行。
    #[inline]
    pub(super) fn get(&self, i: usize) -> usize {
        pick(&self.words, self.bits as usize, i)
    }

    #[inline]
    pub(super) fn set(&mut self, i: usize, v: usize) {
        let bits = self.bits as usize;
        let (word, shift) = locate(i, bits);
        let mask = (((1u32 << bits) - 1) as u16) << shift;
        let w = &mut self.words[word];
        *w = (*w & !mask) | ((v as u16) << shift);
    }
}

/// [`Packed`] 按行去重后的形式。读一格只多查一次行表，不需要整块解开。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Condensed {
    bits: u32,
    index: Box<RowIndex>,
    words: Box<[u16]>,
}

impl Condensed {
    /// 收拢。省不下空间，或一行超过 128 位（调色板多于 256 项）时返回 `None`。
    fn new(p: &Packed) -> Option<Self> {
        if p.bits > 8 {
            return None;
        }
        let n = p.bits as usize;
        let (index, unique) = dedupe(|r| {
            let words = p.row(r).iter().rev();
            words.fold(0u128, |k, &w| (k << 16) | u128::from(w))
        });
        if ROWS + unique.len() * n * 2 >= p.words.len() * 2 {
            return None;
        }
        let words = unique
            .iter()
            .flat_map(|key| (0..n).map(move |w| (key >> (16 * w)) as u16))
            .collect();
        Some(Self {
            bits: p.bits,
            index: Box::new(index),
            words,
        })
    }

    #[inline]
    fn row(&self, r: usize) -> &[u16] {
        let n = self.bits as usize;
        &self.words[self.index[r] as usize * n..][..n]
    }

    fn expand(&self) -> Packed {
        Packed {
            bits: self.bits,
            words: (0..ROWS).flat_map(|r| self.row(r)).copied().collect(),
        }
    }
}

/// 逐格下标，两种存法之一。读法相同，写之前必须展开。
#[derive(Clone, Debug)]
pub(super) enum Cells {
    Packed(Packed),
    Condensed(Condensed),
}

impl Cells {
    #[inline]
    pub(super) fn bits(&self) -> u32 {
        match self {
            Cells::Packed(p) => p.bits,
            Cells::Condensed(c) => c.bits,
        }
    }

    /// 第 `r` 行的位内容。位宽相同时，两行内容相等当且仅当各格下标相等。
    #[inline]
    pub(super) fn row(&self, r: usize) -> &[u16] {
        match self {
            Cells::Packed(p) => p.row(r),
            Cells::Condensed(c) => c.row(r),
        }
    }

    #[inline]
    pub(super) fn get(&self, i: usize) -> usize {
        match self {
            Cells::Packed(p) => p.get(i),
            Cells::Condensed(c) => pick(c.row(i / ROW), c.bits as usize, i % ROW),
        }
    }

    /// 第 `r` 行 16 格的下标，按 x 升序。
    pub(super) fn decode_row(&self, r: usize) -> [u16; ROW] {
        let (row, bits) = (self.row(r), self.bits() as usize);
        std::array::from_fn(|x| pick(row, bits, x) as u16)
    }

    /// 取出可写的形式，收拢着的先展开。
    pub(super) fn writable(&mut self) -> &mut Packed {
        if let Cells::Condensed(c) = self {
            *self = Cells::Packed(c.expand());
        }
        match self {
            Cells::Packed(p) => p,
            Cells::Condensed(_) => unreachable!("刚展开过"),
        }
    }

    /// 换成收拢形式，返回是否有变化。
    pub(super) fn condense(&mut self) -> bool {
        let Cells::Packed(p) = self else { return false };
        let Some(c) = Condensed::new(p) else {
            return false;
        };
        *self = Cells::Condensed(c);
        true
    }

    pub(super) fn heap_bytes(&self) -> usize {
        match self {
            Cells::Packed(p) => p.words.len() * 2,
            Cells::Condensed(c) => ROWS + c.words.len() * 2,
        }
    }
}

/// 存法不同不影响相等：只看位宽和各行内容。
impl PartialEq for Cells {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits() && (0..ROWS).all(|r| self.row(r) == other.row(r))
    }
}

impl Eq for Cells {}

// 行表覆盖整个区块。
const _: () = assert!(ROWS * ROW == CHUNK_VOLUME);
