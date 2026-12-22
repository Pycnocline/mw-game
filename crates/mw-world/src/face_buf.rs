//! 网格采样用的 18³ 扁平邻域缓冲：覆盖当前区块 `0..16` 及其外扩 1 格边界 `-1..=16`。
//!
//! 方块按“代号”存放：邻域里每种方块一个从 0 起的小编号，代号相等当且仅当方块编号相等。

use std::collections::HashMap;
use std::hash::BuildHasherDefault;

use crate::block::{BlockId, AIR};
use crate::chunk::Chunk;
use crate::chunk_map::PosHasher;
use crate::coords::{BlockPos, ChunkPos, LocalPos, CHUNK_SIZE};
use crate::world::{BlockAccess, Light};

/// 缓冲边长。
pub(crate) const BUF: usize = CHUNK_SIZE as usize + 2;
/// 缓冲里的行数，一行 [`BUF`] 格，沿 x 排列，行号为 `y * BUF + z`。
pub(crate) const BUF_ROWS: usize = BUF * BUF;
/// 缓冲里的格数。
pub(crate) const BUF3: usize = BUF_ROWS * BUF;
/// 沿 x、y、z 走一格时下标的增量。
pub(crate) const STRIDE: [usize; 3] = [1, BUF_ROWS, BUF];

#[inline]
fn buf_idx(x: usize, y: usize, z: usize) -> usize {
    (y * BUF + z) * BUF + x
}

/// 邻域里出现过的方块，下标为代号。空气的代号固定为 0。
struct Codes {
    ids: Vec<BlockId>,
    /// 正在读的区块里，调色板下标对应的代号，用到才登记。逐区块清空重用。
    known: Vec<Option<u16>>,
    of: HashMap<BlockId, u16, BuildHasherDefault<PosHasher>>,
}

impl Codes {
    fn new() -> Self {
        let mut codes = Codes {
            ids: Vec::with_capacity(32),
            known: Vec::with_capacity(32),
            of: HashMap::with_capacity_and_hasher(28, Default::default()),
        };
        codes.intern(AIR);
        codes
    }

    fn intern(&mut self, id: BlockId) -> u16 {
        *self.of.entry(id).or_insert_with(|| {
            self.ids.push(id);
            // 缓冲不到 6000 格，代号用不完 16 位。
            (self.ids.len() - 1) as u16
        })
    }
}

/// 缓存 `chunk` 周围 18³ 格的方块代号与打包光照（高 4 位天光，低 4 位方块光）。
pub(crate) struct NeighborBuf {
    origin: BlockPos,
    codes: Box<[u16; BUF3]>,
    ids: Vec<BlockId>,
    lights: Box<[u8; BUF3]>,
}

/// 一个相邻区块与缓冲重叠的部分，各轴为区块内坐标的半开区间。
struct Overlap {
    pos: ChunkPos,
    from: [usize; 3],
    to: [usize; 3],
    /// 区块内坐标加上它得到缓冲坐标。
    shift: [i32; 3],
}

impl Overlap {
    fn new(chunk: ChunkPos, d: [i32; 3]) -> Self {
        let range = |d: i32| match d {
            -1 => (CHUNK_SIZE as usize - 1, CHUNK_SIZE as usize),
            0 => (0, CHUNK_SIZE as usize),
            _ => (0, 1),
        };
        Overlap {
            pos: ChunkPos::new(chunk.x + d[0], chunk.y + d[1], chunk.z + d[2]),
            from: d.map(|d| range(d).0),
            to: d.map(|d| range(d).1),
            shift: d.map(|d| d * CHUNK_SIZE + 1),
        }
    }

    /// 逐行给出 `(区块内 y, z, 这一行在缓冲里的下标区间)`。
    fn rows(&self) -> impl Iterator<Item = (usize, usize, std::ops::Range<usize>)> + '_ {
        let at = |axis: usize, v: usize| (v as i32 + self.shift[axis]) as usize;
        (self.from[1]..self.to[1]).flat_map(move |y| {
            (self.from[2]..self.to[2]).map(move |z| {
                let start = buf_idx(at(0, self.from[0]), at(1, y), at(2, z));
                (y, z, start..start + self.to[0] - self.from[0])
            })
        })
    }

    /// 某一行第 `i` 格的世界坐标。
    fn world_pos(&self, i: usize, y: usize, z: usize) -> BlockPos {
        let x = self.from[0] + i;
        self.pos.origin().offset([x as i32, y as i32, z as i32])
    }

    fn copy_chunk(&self, c: &Chunk, codes: &mut Codes, out: &mut [u16; BUF3]) {
        if let Some(id) = c.uniform() {
            let code = codes.intern(id);
            if code != 0 {
                self.rows().for_each(|(_, _, r)| out[r].fill(code));
            }
            return;
        }
        // 只贴着一层的邻区多半用不全自己的调色板，所以用到才登记。
        codes.known.clear();
        codes.known.resize(c.palette().len(), None);
        let mut code = |p: usize| match codes.known[p] {
            Some(code) => code,
            None => {
                let code = codes.intern(c.palette()[p]);
                codes.known[p] = Some(code);
                code
            }
        };
        let whole = self.to[0] - self.from[0] == CHUNK_SIZE as usize;
        for (y, z, r) in self.rows() {
            let row = y * CHUNK_SIZE as usize + z;
            if whole {
                let cells = c.palette_row(row);
                for (slot, p) in out[r].iter_mut().zip(cells) {
                    *slot = code(p as usize);
                }
            } else {
                let i = LocalPos::new(self.from[0] as u8, y as u8, z as u8).index();
                out[r.start] = code(c.palette_index(i));
            }
        }
    }

    /// 视图不给区块引用时逐格问，保持与 `block()` 一致。
    fn ask_blocks(&self, world: &dyn BlockAccess, codes: &mut Codes, out: &mut [u16; BUF3]) {
        let mut last = (AIR, 0);
        for (y, z, r) in self.rows() {
            for (i, slot) in out[r].iter_mut().enumerate() {
                let id = world.block(self.world_pos(i, y, z)).unwrap_or(AIR);
                if id != last.0 {
                    last = (id, codes.intern(id));
                }
                *slot = last.1;
            }
        }
    }

    fn copy_light(&self, world: &dyn BlockAccess, out: &mut [u8; BUF3]) {
        if let Some(light) = world.light_ref(self.pos) {
            for (y, z, r) in self.rows() {
                let row = light.row(y * CHUNK_SIZE as usize + z);
                out[r].copy_from_slice(&row[self.from[0]..self.to[0]]);
            }
            return;
        }
        for (y, z, r) in self.rows() {
            for (i, slot) in out[r].iter_mut().enumerate() {
                let l = world.light(self.world_pos(i, y, z));
                *slot = (l.sky << 4) | (l.block & 15);
            }
        }
    }
}

impl NeighborBuf {
    /// 从只读世界视图批量填充 18³ 邻域。对支持 `chunk_ref`/`light_ref`/`is_uniform_air`
    /// 的视图走快路径，否则逐格退回 `block()`/`light()` 以保持所有 `BlockAccess` 实现语义一致。
    pub(crate) fn collect(world: &dyn BlockAccess, chunk: ChunkPos) -> Self {
        let mut codes = Codes::new();
        let mut cells = Box::new([0u16; BUF3]);
        let mut lights = Box::new([0u8; BUF3]);
        for i in 0..27 {
            let part = Overlap::new(chunk, [i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1]);
            if !world.is_uniform_air(part.pos) {
                match world.chunk_ref(part.pos) {
                    Some(c) => part.copy_chunk(c, &mut codes, &mut cells),
                    None => part.ask_blocks(world, &mut codes, &mut cells),
                }
            }
            part.copy_light(world, &mut lights);
        }
        NeighborBuf {
            origin: chunk.origin(),
            codes: cells,
            ids: codes.ids,
            lights,
        }
    }

    /// 出现过的方块，下标为代号。
    pub(crate) fn ids(&self) -> &[BlockId] {
        &self.ids
    }

    /// 逐格代号，下标按 [`STRIDE`] 推算。
    pub(crate) fn codes(&self) -> &[u16; BUF3] {
        &self.codes
    }

    /// 逐格光照，下标同 [`NeighborBuf::codes`]。
    pub(crate) fn lights(&self) -> &[u8; BUF3] {
        &self.lights
    }

    #[inline]
    fn index(&self, pos: BlockPos) -> Option<usize> {
        let x = pos.x.wrapping_sub(self.origin.x).wrapping_add(1) as u32 as usize;
        let y = pos.y.wrapping_sub(self.origin.y).wrapping_add(1) as u32 as usize;
        let z = pos.z.wrapping_sub(self.origin.z).wrapping_add(1) as u32 as usize;
        (x < BUF && y < BUF && z < BUF).then(|| buf_idx(x, y, z))
    }

    /// 下标 `i` 的世界坐标。
    pub(crate) fn pos(&self, i: usize) -> BlockPos {
        let [x, y, z] = [i % BUF, i / BUF_ROWS, i / BUF % BUF];
        self.origin
            .offset([x as i32 - 1, y as i32 - 1, z as i32 - 1])
    }

    #[inline]
    pub(crate) fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.index(pos).map(|i| self.ids[self.codes[i] as usize])
    }

    #[inline]
    pub(crate) fn light(&self, pos: BlockPos) -> Option<Light> {
        self.index(pos).map(|i| {
            let v = self.lights[i];
            Light {
                sky: v >> 4,
                block: v & 15,
            }
        })
    }
}
