//! 可见面剔除：每行 18 格的性质存成位图，一次位运算得出一整行朝某个方向露出的面。

use crate::block::BlockId;
use crate::coords::{BlockPos, Face};
use crate::face_buf::{NeighborBuf, BUF, BUF_ROWS};
use crate::look::{class, Look};

/// 区块边长。
pub(crate) const S: usize = BUF - 2;
/// 一行里属于本区块的位（两端各有一格邻区）。
const INNER: u32 = ((1 << S) - 1) << 1;

/// 一个方向上露出的面。`rows[层][j]` 的第 i 位对应该层第 j 行第 i 格，
/// 层、i、j 分别沿 [`Face::axes`] 的法线、u、v 轴。
pub(crate) type FaceRows = [[u16; S]; S];

/// 按行的性质位图，外加查部分遮挡与同种相邻要用的逐格代号。
pub(crate) struct Masks {
    rows: Box<[[u32; BUF_ROWS]; class::COUNT]>,
}

/// 依次给出 `bits` 里置位的下标。
pub(crate) fn ones(mut bits: u32) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (bits != 0).then(|| {
            let i = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            i
        })
    })
}

/// 8 个字节看成 8×8 位矩阵后转置：结果第 b 个字节的第 i 位，是第 i 个字节的第 b 位。
fn transpose(mut x: u64) -> u64 {
    for (shift, mask) in [
        (7, 0x00AA_00AA_00AA_00AA),
        (14, 0x0000_CCCC_0000_CCCC),
        (28, 0x0000_0000_F0F0_F0F0),
    ] {
        let t = (x ^ (x >> shift)) & mask;
        x ^= t ^ (t << shift);
    }
    x
}

impl Masks {
    pub(crate) fn new(buf: &NeighborBuf, looks: &[Look]) -> Masks {
        let mut rows = Box::new([[0u32; BUF_ROWS]; class::COUNT]);
        for (r, codes) in buf.codes().chunks_exact(BUF).enumerate() {
            for (part, cells) in codes.chunks(8).enumerate() {
                let mut bytes = [0u8; 8];
                for (b, &code) in bytes.iter_mut().zip(cells) {
                    *b = looks[code as usize].class;
                }
                let bits = transpose(u64::from_le_bytes(bytes));
                for (c, of_class) in rows.iter_mut().enumerate() {
                    of_class[r] |= ((bits >> (8 * c)) as u32 & 0xff) << (8 * part);
                }
            }
        }
        Masks { rows }
    }

    /// 本区块里带某种性质的格子，按 y、z、x 升序给出区块内坐标。
    pub(crate) fn cells(&self, bit: u8) -> impl Iterator<Item = [i32; 3]> + '_ {
        let rows = &self.rows[bit as usize];
        (0..S * S).flat_map(move |r| {
            let (y, z) = (r / S, r % S);
            let bits = rows[(y + 1) * BUF + z + 1] & INNER;
            ones(bits).map(move |x| [x as i32 - 1, y as i32, z as i32])
        })
    }

    /// 朝 `Face::ALL[fi]` 露出的整方块面，返回面数。规则同 [`crate::face::Sampler::face_info_for`]。
    /// `real` 给出世界里真正的方块，邻区块为了画法读作空气时用它。
    pub(crate) fn exposed(
        &self,
        buf: &NeighborBuf,
        looks: &[Look],
        fi: usize,
        hide_between_leaves: bool,
        real: &dyn Fn(BlockPos) -> Option<BlockId>,
        out: &mut FaceRows,
    ) -> usize {
        *out = [[0; S]; S];
        let mut count = 0;
        let face = Face::ALL[fi];
        // 邻格在哪一行，以及它的位要移多少才与本格对齐。
        let (row_step, side) = match face {
            Face::PosX => (0, 1),
            Face::NegX => (0, -1),
            Face::PosY => (BUF as isize, 0),
            Face::NegY => (-(BUF as isize), 0),
            Face::PosZ => (1, 0),
            Face::NegZ => (-1, 0),
        };
        let align = |bits: u32| match side {
            1 => bits >> 1,
            -1 => bits << 1,
            _ => bits,
        };
        let toward_me = fi ^ 1;
        let of = |c: u8, r: usize| self.rows[c as usize][r];
        for y in 0..S {
            for z in 0..S {
                let r = (y + 1) * BUF + z + 1;
                let mut seen = of(class::CUBE, r) & INNER;
                if seen == 0 {
                    continue;
                }
                let n = r.wrapping_add_signed(row_step);
                seen &= !align(of(class::OCCLUDES, n));
                if hide_between_leaves {
                    seen &= !(of(class::BUSHY, r) & align(of(class::BUSHY, n)));
                }
                // 少见的两种情形逐格查：邻格只遮部分方向，或同种半透明方块相邻。
                let rare = align(of(class::OCCLUDES_SOME, n)) | of(class::TRANSLUCENT, r);
                for x in ones(seen & rare) {
                    let me = buf.codes()[r * BUF + x];
                    let beyond = (n * BUF + x).wrapping_add_signed(side);
                    let next = buf.codes()[beyond];
                    let same = looks[me as usize].has(class::TRANSLUCENT)
                        && (me == next
                            || (next == 0
                                && real(buf.pos(beyond)) == Some(buf.ids()[me as usize])));
                    if same || looks[next as usize].covers(toward_me) {
                        seen &= !(1 << x);
                    }
                }
                count += seen.count_ones() as usize;
                let bits = (seen >> 1) as u16;
                match face {
                    Face::NegY => out[y][z] = bits,
                    Face::PosZ => out[z][y] = bits,
                    Face::PosX => ones(bits.into()).for_each(|x| out[x][z] |= 1 << y),
                    Face::NegX => ones(bits.into()).for_each(|x| out[x][y] |= 1 << z),
                    Face::PosY => ones(bits.into()).for_each(|x| out[y][x] |= 1 << z),
                    Face::NegZ => ones(bits.into()).for_each(|x| out[z][x] |= 1 << y),
                }
            }
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn transpose_swaps_byte_and_bit_positions() {
        for byte in 0..8 {
            for bit in 0..8 {
                assert_eq!(transpose(1 << (8 * byte + bit)), 1 << (8 * bit + byte));
            }
        }
        let x = 0x0123_4567_89ab_cdef;
        assert_eq!(transpose(transpose(x)), x);
    }

    #[test]
    fn cell_lists_match_a_plain_scan_in_order() {
        let mut r = Registry::new();
        let mut plant = BlockDef::solid("base:plant", 1);
        plant.opaque = false;
        plant.shape = Shape::Cross(Aabb::FULL);
        let mut leaves = BlockDef::solid("base:leaves", 2);
        leaves.opaque = false;
        leaves.finish.bushy = Some(3);
        let mut ids = vec![AIR];
        for def in [BlockDef::solid("base:stone", 0), plant, leaves] {
            ids.push(r.register(def).unwrap());
        }
        let home = ChunkPos::new(-2, 0, 3);
        let mut w = World::new();
        let mut h = 9u32;
        for c in home.neighbors26().into_iter().chain([home]) {
            let mut chunk = Chunk::default();
            for i in 0..CHUNK_VOLUME {
                h = h.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                chunk.set(LocalPos::from_index(i), ids[(h >> 9) as usize % 4]);
            }
            w.insert_chunk(c, chunk);
        }
        let s = crate::face::Sampler::new(&w, &r, home);
        for bit in 0..class::COUNT as u8 {
            let plain = (0..CHUNK_VOLUME).map(LocalPos::from_index).filter(|&p| {
                let id = w.chunk(home).unwrap().get(p);
                Look::new(&r, id).has(bit)
            });
            let plain: Vec<_> = plain.map(|p| [p.x, p.y, p.z].map(i32::from)).collect();
            assert_eq!(s.masks.cells(bit).collect::<Vec<_>>(), plain, "第 {bit} 种");
        }
    }

    #[test]
    fn opposite_faces_are_one_bit_apart() {
        for (i, f) in Face::ALL.into_iter().enumerate() {
            assert_eq!(Face::ALL[i ^ 1], f.opposite());
        }
    }
}
