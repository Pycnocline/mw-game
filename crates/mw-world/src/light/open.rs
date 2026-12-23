//! 刚改过方块、光照还没算完的区块：把手头已有的亮度向新打开的格子传开，供网格先上屏。
//!
//! [`estimate_sky`](super::estimate_sky) 只竖直照一趟，炸出来的坑壁和悬空的底下是黑的。
//! 这里在它之后补一趟向四周传播，只改传进来的这份快照，不写回世界。
//! 已有的亮度只升不降：挖开和炸开只会让格子变亮。

use std::sync::Arc;

use super::spread;
use crate::block::{BlockId, BlockRegistry};
use crate::coords::{ChunkPos, CHUNK_VOLUME};
use crate::light_rows::LightRows;
use crate::rows::ROW;
use crate::world_share::SharedChunk;

/// 不透明。
const SOLID: u8 = 15;

/// 一片按区块排开的格子；缺的区块当实心。
struct Grid {
    size: [usize; 3],
    cost: Vec<u8>,
    light: Vec<u8>,
}

impl Grid {
    fn index(&self, [x, y, z]: [usize; 3]) -> usize {
        (y * self.size[2] + z) * self.size[0] + x
    }

    /// `i` 的六个邻居和走过去是不是向下。
    fn around(&self, i: usize, mut each: impl FnMut(usize, bool)) {
        let [w, h, d] = self.size;
        let (x, z, y) = (i % w, i / w % d, i / (w * d));
        let steps = [
            (x > 0, i.wrapping_sub(1), false),
            (x + 1 < w, i + 1, false),
            (z > 0, i.wrapping_sub(w), false),
            (z + 1 < d, i + w, false),
            (y > 0, i.wrapping_sub(w * d), true),
            (y + 1 < h, i + w * d, false),
        ];
        for (inside, at, down) in steps {
            if inside {
                each(at, down);
            }
        }
    }

    /// 天光（`shift` 为 4）或方块光（为 0）传进 `open` 里的格子，从亮到暗。
    /// 只看要改的格子：先各自从邻居取亮度，再从取到的那些往下传。
    fn flood(&mut self, shift: u8, open: &[usize], wanted: &[bool]) {
        let level = |v: u8| (v >> shift) & 15;
        let mut buckets: [Vec<usize>; 16] = Default::default();
        for &i in open {
            let mut best = level(self.light[i]);
            let cost = self.cost[i];
            self.around(i, |from, down| {
                // `down` 是从 `i` 走向 `from` 的方向；光从上面来才算向下。
                let above = !down && from == i + self.size[0] * self.size[2];
                let to = spread(level(self.light[from]), shift == 4, above, cost);
                best = best.max(to);
            });
            if best > level(self.light[i]) {
                self.light[i] = (self.light[i] & !(15 << shift)) | (best << shift);
                buckets[usize::from(best)].push(i);
            }
        }
        for from in (2..16u8).rev() {
            let mut next = 0;
            while next < buckets[usize::from(from)].len() {
                let i = buckets[usize::from(from)][next];
                next += 1;
                let mut reached = [(0, 0); 6];
                let mut n = 0;
                self.around(i, |at, down| {
                    let to = spread(from, shift == 4, down, self.cost[at]);
                    if wanted[at] && to > level(self.light[at]) {
                        reached[n] = (at, to);
                        n += 1;
                    }
                });
                for &(at, to) in &reached[..n] {
                    self.light[at] = (self.light[at] & !(15 << shift)) | (to << shift);
                    buckets[usize::from(to)].push(at);
                }
            }
        }
    }
}

/// 一个区块里第 `y` 层第 `z` 行第 `x` 格在快照格子里的下标。
fn cell(grid: &Grid, base: [usize; 3], i: usize) -> usize {
    let (x, z, y) = (i % ROW, i / ROW % ROW, i / (ROW * ROW));
    grid.index([base[0] + x, base[1] + y, base[2] + z])
}

/// 把 `parts` 里已有的亮度传进 `stale` 那些区块的透光格子。要先跑过
/// [`estimate_sky`](super::estimate_sky)。
pub fn estimate_open(parts: &mut [SharedChunk], stale: &[ChunkPos], registry: &dyn BlockRegistry) {
    if stale.is_empty() || parts.is_empty() {
        return;
    }
    let axes = |p: ChunkPos| [p.x, p.y, p.z];
    let mut lo = axes(parts[0].pos);
    let mut hi = lo;
    for p in parts.iter() {
        for (a, v) in axes(p.pos).into_iter().enumerate() {
            lo[a] = lo[a].min(v);
            hi[a] = hi[a].max(v);
        }
    }
    let size: [usize; 3] = std::array::from_fn(|a| (hi[a] - lo[a] + 1) as usize * ROW);
    let base = |p: ChunkPos| std::array::from_fn(|a| (axes(p)[a] - lo[a]) as usize * ROW);
    let cells = size.iter().product();
    let mut grid = Grid {
        size,
        cost: vec![SOLID; cells],
        light: vec![0; cells],
    };
    for p in parts.iter() {
        let cost = |&id: &BlockId| match registry.is_opaque(id) {
            true => SOLID,
            false => registry.light_filter(id).min(SOLID),
        };
        let costs: Vec<u8> = p.chunk.palette().iter().map(cost).collect();
        let base = base(p.pos);
        for r in 0..ROW * ROW {
            let codes = p.chunk.palette_row(r);
            for (x, code) in codes.iter().enumerate() {
                let at = cell(&grid, base, r * ROW + x);
                grid.cost[at] = costs[usize::from(*code)];
            }
        }
        if let Some(light) = &p.light {
            for (i, &v) in light.iter().enumerate() {
                let at = cell(&grid, base, i);
                grid.light[at] = v;
            }
        }
    }
    let mut wanted = vec![false; cells];
    let mut open = Vec::new();
    for p in parts.iter().filter(|p| stale.contains(&p.pos)) {
        let base = base(p.pos);
        for i in 0..CHUNK_VOLUME {
            let at = cell(&grid, base, i);
            if grid.cost[at] < SOLID {
                wanted[at] = true;
                open.push(at);
            }
        }
    }
    grid.flood(4, &open, &wanted);
    grid.flood(0, &open, &wanted);
    for p in parts.iter_mut().filter(|p| stale.contains(&p.pos)) {
        let base = base(p.pos);
        let mut out = [0u8; CHUNK_VOLUME];
        for (i, v) in out.iter_mut().enumerate() {
            *v = grid.light[cell(&grid, base, i)];
        }
        p.light = Some(Arc::new(LightRows::new(&out)));
    }
}
