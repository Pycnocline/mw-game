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

#[inline]
fn join(a: u16, b: u16, c: u16, d: u16) -> u64 {
    [d, c, b, a]
        .into_iter()
        .fold(0, |k, w| (k << 16) | u64::from(w))
}

/// 一批格子（每项 `bits` 位，不超过一行、不超过 64 位）里有没有等于 `wanted` 之一的。
#[inline]
fn any_equal(cells: u64, bits: u32, wanted: &[usize]) -> bool {
    let used = u64::MAX >> (64 - (ROW as u32 * bits).min(64));
    // 每项最低位为 1；乘以下标就是每项都是该下标的样子。
    let ones = used / ((1 << bits) - 1);
    let tops = ones << (bits - 1);
    wanted.iter().any(|&i| {
        // 有某项全为 0 时，最低的那项减 1 会借位，最高位变成 1；没有则处处不借位。
        let x = cells ^ (ones * i as u64);
        x.wrapping_sub(ones) & !x & tops != 0
    })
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
        // 位宽写成常量，编译器才能展开整行。
        fn unpack<const BITS: usize>(row: &[u16]) -> [u16; ROW] {
            std::array::from_fn(|x| pick(row, BITS, x) as u16)
        }
        let row = self.row(r);
        match self.bits() {
            1 => unpack::<1>(row),
            2 => unpack::<2>(row),
            4 => unpack::<4>(row),
            8 => unpack::<8>(row),
            _ => unpack::<16>(row),
        }
    }

    /// 第 `r` 行有没有下标等于 `wanted` 之一的格子。整行一起比，不逐格解开。
    #[inline]
    pub(super) fn row_has(&self, r: usize, wanted: &[usize]) -> bool {
        let bits = self.bits();
        match *self.row(r) {
            [a] => any_equal(u64::from(a), bits, wanted),
            [a, b] => any_equal(u64::from(a) | (u64::from(b) << 16), bits, wanted),
            [a, b, c, d] => any_equal(join(a, b, c, d), bits, wanted),
            [a, b, c, d, e, f, g, h] => {
                any_equal(join(a, b, c, d), bits, wanted)
                    || any_equal(join(e, f, g, h), bits, wanted)
            }
            ref wide => wide.iter().any(|&i| wanted.contains(&usize::from(i))),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_row_search_agrees_with_cell_by_cell_search() {
        for bits in [1u32, 2, 4, 8, 16] {
            let kinds = 1usize << bits.min(9);
            let mut p = Packed::new(bits);
            let mut h = 1u32;
            for i in 0..CHUNK_VOLUME {
                h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // 前一半行只用少数几种，后一半随机。
                let k = if i < CHUNK_VOLUME / 2 { 2 } else { kinds };
                p.set(i, (h >> 8) as usize % k);
            }
            let cells = Cells::Packed(p);
            for r in 0..ROWS {
                let row = cells.decode_row(r);
                for wanted in [
                    vec![],
                    vec![0],
                    vec![1],
                    vec![kinds - 1],
                    vec![1, kinds / 2],
                ] {
                    let want = row.iter().any(|&v| wanted.contains(&usize::from(v)));
                    assert_eq!(cells.row_has(r, &wanted), want, "{bits} 位，第 {r} 行");
                }
            }
        }
    }
}
