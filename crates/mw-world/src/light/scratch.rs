//! 光照计算的线程局部工作缓冲，以及区块与缓冲之间的载入、取出。
//!
//! 缓冲不整体清零：每个区块载入时都会写满自己的 16³ 格，未加载的区块写成不透明。
//! 没有载入过的部分留着上次计算的内容，不能读。

use std::cell::RefCell;
use std::collections::VecDeque;

use super::{chunk_at, idx, origin, N3};
use crate::block::BlockRegistry;
use crate::coords::{ChunkPos, CHUNK_VOLUME};
use crate::rows::{ROW, ROWS};
use crate::world::World;

/// `compute_region` 复用的一组临时数组与 BFS 队列。
pub(super) struct LightScratch {
    pub(super) opaque: Vec<bool>,
    pub(super) emit: Vec<u8>,
    pub(super) filter: Vec<u8>,
    pub(super) sky: Vec<u8>,
    pub(super) block: Vec<u8>,
    pub(super) queue: VecDeque<usize>,
    /// 一个区块各调色板项的光学属性。
    props: Vec<(bool, u8, u8)>,
}

impl Default for LightScratch {
    fn default() -> Self {
        Self {
            opaque: vec![true; N3],
            emit: vec![0; N3],
            filter: vec![0; N3],
            sky: vec![0; N3],
            block: vec![0; N3],
            queue: VecDeque::new(),
            props: Vec::new(),
        }
    }
}

/// 范围内第 `n` 个区块第 `r` 行（`y * 16 + z`）在缓冲里的起始下标。
fn row_start(n: usize, r: usize) -> usize {
    let (ox, oy, oz) = origin(n);
    idx(ox, oy + r / 16, oz + r % 16)
}

impl LightScratch {
    /// 载入第 `n` 个区块的光学属性。未加载的区块视为不透明、不发光。
    pub(super) fn load_blocks(
        &mut self,
        world: &World,
        registry: &dyn BlockRegistry,
        base: ChunkPos,
        n: usize,
    ) {
        let chunk = world.chunk(chunk_at(base, n));
        self.props.clear();
        match chunk {
            Some(c) => self.props.extend(c.palette().iter().map(|&id| {
                (
                    registry.is_opaque(id),
                    registry.emission(id),
                    registry.light_filter(id),
                )
            })),
            None => self.props.push((true, 0, 0)),
        }
        let single = chunk.is_none_or(|c| c.uniform().is_some());
        for r in 0..ROWS {
            let cells = row_start(n, r)..row_start(n, r) + ROW;
            let opaque = &mut self.opaque[cells.clone()];
            let emit = &mut self.emit[cells.clone()];
            let filter = &mut self.filter[cells];
            if let (false, Some(c)) = (single, chunk) {
                let codes = c.palette_row(r);
                for x in 0..ROW {
                    (opaque[x], emit[x], filter[x]) = self.props[codes[x] as usize];
                }
            } else {
                opaque.fill(self.props[0].0);
                emit.fill(self.props[0].1);
                filter.fill(self.props[0].2);
            }
        }
    }

    /// 载入第 `n` 个区块已存的光照，没有时为全黑。
    pub(super) fn load_light(&mut self, world: &World, base: ChunkPos, n: usize) {
        let light = world.light_chunk(chunk_at(base, n));
        for r in 0..ROWS {
            let cells = row_start(n, r)..row_start(n, r) + ROW;
            let sky = &mut self.sky[cells.clone()];
            let block = &mut self.block[cells];
            let Some(light) = light else {
                sky.fill(0);
                block.fill(0);
                continue;
            };
            let row = light.row(r);
            for x in 0..ROW {
                (sky[x], block[x]) = (row[x] >> 4, row[x] & 15);
            }
        }
    }

    /// 清空全部光照，供整区泛洪从零开始。
    pub(super) fn clear_light(&mut self) {
        self.sky.fill(0);
        self.block.fill(0);
    }

    /// 取出第 `n` 个区块算好的光照。
    pub(super) fn light_cells(&self, n: usize) -> [u8; CHUNK_VOLUME] {
        let mut out = [0u8; CHUNK_VOLUME];
        for (r, row) in out.chunks_exact_mut(ROW).enumerate() {
            let cells = row_start(n, r)..row_start(n, r) + ROW;
            let (sky, block) = (&self.sky[cells.clone()], &self.block[cells]);
            for x in 0..ROW {
                row[x] = (sky[x] << 4) | block[x];
            }
        }
        out
    }

    /// 调试构建里把缓冲涂成显眼的错误值，漏载入的读取会让对照测试失败。
    pub(super) fn poison(&mut self) {
        if cfg!(debug_assertions) {
            self.opaque.fill(false);
            self.emit.fill(15);
            self.filter.fill(0);
            self.sky.fill(15);
            self.block.fill(15);
        }
    }
}

thread_local! {
    static SCRATCH: RefCell<LightScratch> = RefCell::new(LightScratch::default());
}

/// 在当前线程的复用缓冲上执行光照计算闭包。
pub(super) fn with_scratch<R>(f: impl FnOnce(&mut LightScratch) -> R) -> R {
    SCRATCH.with(|cell| f(&mut cell.borrow_mut()))
}
