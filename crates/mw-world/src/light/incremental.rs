//! 编辑光照的增量路径：把区块与上次计算时的方块逐格比对，只对变化的格子先移除再补光。
//!
//! 起点是区块已存的光照（上次泛洪的结果），所以结果与整区泛洪逐格一致：
//! 先把变化格以及可能由它们供光的格子清零（保守判定，相等即清），再从剩余的亮格、
//! 发光体和范围外边界重新泛洪。初次加载、边界光照待重算的区块没有基线，走整区泛洪。

use std::collections::VecDeque;
use std::sync::Arc;

use super::scratch::LightScratch;
use super::{flood, idx, spread, N};
use crate::block::BlockRegistry;
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face, LocalPos};
use crate::world::World;

/// 变化格超过这个数就放弃增量：编辑成片时整区泛洪更划算。
const MAX_CHANGED: usize = 1024;

/// 轴向与方向：(坐标轴, 正向)。轴 1 是竖直。
const DIRS: [(usize, bool); 6] = [
    (0, true),
    (0, false),
    (1, true),
    (1, false),
    (2, true),
    (2, false),
];
const STRIDE: [usize; 3] = [1, N * N, N];

fn coords(i: usize) -> [usize; 3] {
    [i % N, i / (N * N), (i / N) % N]
}

/// 找出 `base` 起 3×3×3 区块范围里自上次光照计算以来光学属性变了的格子（范围内下标）。
/// 任一已加载区块缺少基线或已存光照、或变化太多时返回 `None`。
pub(super) fn changed_cells(
    world: &World,
    registry: &dyn BlockRegistry,
    base: ChunkPos,
    loaded: &[bool; 27],
) -> Option<Vec<usize>> {
    let mut out = Vec::new();
    for n in (0..27usize).filter(|&n| loaded[n]) {
        let cp = super::chunk_at(base, n);
        let (old, cur) = (world.lit_chunk(cp)?, world.chunk_arc(cp)?);
        world.light_chunk(cp)?;
        if Arc::ptr_eq(old, cur) {
            continue;
        }
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        diff_chunk(registry, old, cur, [ox, oy, oz], &mut out);
        if out.len() > MAX_CHANGED {
            return None;
        }
    }
    Some(out)
}

fn diff_chunk(
    registry: &dyn BlockRegistry,
    old: &Chunk,
    cur: &Chunk,
    [ox, oy, oz]: [usize; 3],
    out: &mut Vec<usize>,
) {
    let props = |id| {
        (
            registry.is_opaque(id),
            registry.emission(id),
            registry.light_filter(id),
        )
    };
    if let (Some(a), Some(b)) = (old.uniform(), cur.uniform()) {
        if a == b || props(a) == props(b) {
            return;
        }
    }
    for i in 0..crate::coords::CHUNK_VOLUME {
        let p = LocalPos::from_index(i);
        let (a, b) = (old.get(p), cur.get(p));
        if a != b && props(a) != props(b) {
            out.push(idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize));
        }
    }
}

/// 把已存光照载入缓冲，对天光和方块光各做一遍移除再补光。
pub(super) fn relight(
    sc: &mut LightScratch,
    world: &World,
    base: BlockPos,
    loaded: &[bool; 27],
    changed: &[usize],
) {
    load_stored(sc, world, base.chunk(), loaded);
    let LightScratch {
        opaque,
        emit,
        filter,
        sky,
        block,
        queue,
    } = sc;
    for (lv, is_sky) in [(sky, true), (block, false)] {
        queue.clear();
        let removed = remove(lv, opaque, filter, is_sky, changed, queue);
        reseed(
            lv,
            opaque,
            emit,
            filter,
            is_sky,
            (world, base, loaded),
            (&removed, changed),
            queue,
        );
        flood(lv, opaque, filter, is_sky, queue);
    }
}

fn load_stored(sc: &mut LightScratch, world: &World, base: ChunkPos, loaded: &[bool; 27]) {
    for n in (0..27usize).filter(|&n| loaded[n]) {
        let Some(data) = world.light_chunk(super::chunk_at(base, n)) else {
            continue;
        };
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        for (i, v) in data.iter().enumerate() {
            let p = LocalPos::from_index(i);
            let g = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
            sc.sky[g] = v >> 4;
            sc.block[g] = v & 15;
        }
    }
}

/// 清零变化格，并沿“可能由它供光”的格子扩散清零。邻居的值大于经过它传来的值，
/// 说明另有来源，不清零，只把它排进补光队列。返回被清零的格子。
fn remove(
    lv: &mut [u8],
    opaque: &[bool],
    filter: &[u8],
    sky: bool,
    changed: &[usize],
    relight_q: &mut VecDeque<usize>,
) -> Vec<usize> {
    let mut work: Vec<(usize, u8)> = Vec::new();
    for &e in changed {
        if lv[e] > 0 {
            work.push((e, lv[e]));
            lv[e] = 0;
        }
    }
    let mut head = 0;
    while head < work.len() {
        let (i, old) = work[head];
        head += 1;
        let c = coords(i);
        for (axis, positive) in DIRS {
            if (positive && c[axis] == N - 1) || (!positive && c[axis] == 0) {
                continue;
            }
            let j = if positive {
                i + STRIDE[axis]
            } else {
                i - STRIDE[axis]
            };
            let v = lv[j];
            if v == 0 {
                continue;
            }
            if !opaque[j] && v <= spread(old, sky, axis == 1 && !positive, filter[j]) {
                lv[j] = 0;
                work.push((j, v));
            } else {
                relight_q.push_back(j);
            }
        }
    }
    work.into_iter().map(|(i, _)| i).collect()
}

/// 为被清零的格子和变化格重新找光源：发光体、范围外边界；
/// 变化格的邻居可能把光灌进来（方块变透明或不再过滤），一并排队。
#[allow(clippy::too_many_arguments)]
fn reseed(
    lv: &mut [u8],
    opaque: &[bool],
    emit: &[u8],
    filter: &[u8],
    sky: bool,
    (world, base, loaded): (&World, BlockPos, &[bool; 27]),
    (removed, changed): (&[usize], &[usize]),
    queue: &mut VecDeque<usize>,
) {
    for &i in removed.iter().chain(changed) {
        if !sky && emit[i] > lv[i] {
            lv[i] = emit[i];
        }
        if lv[i] > 0 {
            queue.push_back(i);
        }
        if !opaque[i] {
            seed_cell(world, filter, lv, sky, base, loaded, i, queue);
        }
    }
    for &e in changed {
        let c = coords(e);
        for (axis, positive) in DIRS {
            if (positive && c[axis] == N - 1) || (!positive && c[axis] == 0) {
                continue;
            }
            let j = if positive {
                e + STRIDE[axis]
            } else {
                e - STRIDE[axis]
            };
            if lv[j] > 0 {
                queue.push_back(j);
            }
        }
    }
}

/// 单格版的边界取光：朝范围外或未加载区块的面，从面外取光。
#[allow(clippy::too_many_arguments)]
fn seed_cell(
    world: &World,
    filter: &[u8],
    lv: &mut [u8],
    sky: bool,
    base: BlockPos,
    loaded: &[bool; 27],
    i: usize,
    queue: &mut VecDeque<usize>,
) {
    let c = coords(i);
    for f in Face::ALL {
        let d = f.normal();
        let g = [0, 1, 2].map(|a| c[a] as i32 + d[a]);
        let inside = g.iter().all(|v| (0..N as i32).contains(v));
        if inside {
            let (cx, cy, cz) = (g[0] / 16, g[1] / 16, g[2] / 16);
            if loaded[(cx + cz * 3 + cy * 9) as usize] {
                continue;
            }
        }
        let p = base.offset(g);
        let out = if world.is_loaded(p.chunk()) {
            let l = crate::world::BlockAccess::light(world, p);
            if sky {
                l.sky
            } else {
                l.block
            }
        } else if sky && f == Face::PosY {
            15
        } else {
            0
        };
        let level = spread(out, sky, f == Face::PosY, filter[i]);
        if level > lv[i] {
            lv[i] = level;
            queue.push_back(i);
        }
    }
}
