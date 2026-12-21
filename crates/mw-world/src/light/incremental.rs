//! 编辑光照的增量路径：把区块与上次计算时的方块逐格比对，只对变化的格子先移除再补光。
//!
//! 起点是区块已存的光照（上次泛洪的结果），所以结果与整区泛洪逐格一致：
//! 先把变化格以及可能由它们供光的格子清零（保守判定，相等即清），再从剩余的亮格、
//! 发光体和范围外边界重新泛洪。区块在光走到时才载入缓冲，多数编辑只碰一两个。初次加载、边界光照待重算的区块没有基线，走整区泛洪。

use std::collections::VecDeque;
use std::sync::Arc;

use super::scratch::LightScratch;
use super::seed::{chunk_of, coords, flood, missing_neighbor, DIRS, STRIDE};
use super::{idx, origin, spread, N};
use crate::block::BlockRegistry;
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face, LocalPos};
use crate::world::World;

/// 变化格超过这个数就放弃增量，整区泛洪更划算。约等于两个区块全部改掉。
pub(super) const MAX_CHANGED: usize = 8192;
/// 变化格不超过这个数时，不论散布多广都走增量。
const FEW_CHANGED: usize = 1024;
/// 更多的变化格要挤在每边不超过这么多格的范围里才走增量（如一次开挖）：
/// 散布得广时光会重走大半个计算范围，比整区泛洪慢几倍。
const COMPACT_SPAN: usize = 20;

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
        diff_chunk(registry, old, cur, origin(n), &mut out);
        if out.len() > MAX_CHANGED {
            return None;
        }
    }
    (out.len() <= FEW_CHANGED || compact(&out)).then_some(out)
}

/// 这些格子的包围盒每边是否都不超过 [`COMPACT_SPAN`]。
fn compact(cells: &[usize]) -> bool {
    let (mut lo, mut hi) = ([N; 3], [0; 3]);
    for c in cells.iter().map(|&i| coords(i)) {
        for a in 0..3 {
            lo[a] = lo[a].min(c[a]);
            hi[a] = hi[a].max(c[a]);
        }
    }
    (0..3).all(|a| hi[a] < lo[a] + COMPACT_SPAN)
}

fn diff_chunk(
    registry: &dyn BlockRegistry,
    old: &Chunk,
    cur: &Chunk,
    (ox, oy, oz): (usize, usize, usize),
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
    old.differences(cur, |i, a, b| {
        if props(a) != props(b) {
            let p = LocalPos::from_index(i);
            out.push(idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize));
        }
    });
}

/// 对天光和方块光各做一遍移除再补光。光走到哪个区块才载入哪个，返回载入过的区块，
/// 其余区块的光照没有变化。
pub(super) fn relight(
    sc: &mut LightScratch,
    (world, registry): (&World, &dyn BlockRegistry),
    base: ChunkPos,
    loaded: &[bool; 27],
    changed: &[usize],
) -> [bool; 27] {
    sc.poison();
    let mut ready = [false; 27];
    let load = |sc: &mut LightScratch, ready: &mut [bool; 27], n: usize| {
        if !ready[n] {
            sc.load_blocks(world, registry, base, n);
            sc.load_light(world, base, n);
            ready[n] = true;
        }
    };
    // 变化格与它们的邻居一定会读到。
    for c in changed.iter().map(|&i| coords(i)) {
        load(sc, &mut ready, chunk_of(c));
        while let Some(n) = missing_neighbor(c, &ready) {
            load(sc, &mut ready, n);
        }
    }
    for sky in [true, false] {
        sc.queue.clear();
        let mut work = start_removal(if sky { &mut sc.sky } else { &mut sc.block }, changed);
        let mut head = 0;
        while let Some(n) = remove(sc, sky, &ready, &mut work, &mut head) {
            load(sc, &mut ready, n);
        }
        reseed(
            sc,
            sky,
            (world, base.origin(), loaded),
            work.iter().map(|w| w.0),
            changed,
        );
        loop {
            let lv = if sky { &mut sc.sky } else { &mut sc.block };
            let next = flood::<true>(lv, &sc.opaque, &sc.filter, sky, &ready, &mut sc.queue);
            let Some(n) = next else { break };
            load(sc, &mut ready, n);
        }
    }
    ready
}

/// 清零变化格，返回它们和原来的亮度，作为移除的起点。
fn start_removal(lv: &mut [u8], changed: &[usize]) -> Vec<(usize, u8)> {
    let mut work = Vec::new();
    for &e in changed {
        if lv[e] > 0 {
            work.push((e, lv[e]));
            lv[e] = 0;
        }
    }
    work
}

/// 从 `work[head..]` 起，沿“可能由它供光”的格子扩散清零。邻居的值大于经过它传来的值，
/// 说明另有来源，不清零，只把它排进补光队列。被清零的格子都追加到 `work`。
/// 要走进没载入的区块时停下并返回它的下标，载入后再次调用接着算。
fn remove(
    sc: &mut LightScratch,
    sky: bool,
    ready: &[bool; 27],
    work: &mut Vec<(usize, u8)>,
    head: &mut usize,
) -> Option<usize> {
    let lv = if sky { &mut sc.sky } else { &mut sc.block };
    while *head < work.len() {
        let (i, old) = work[*head];
        let c = coords(i);
        if let Some(n) = missing_neighbor(c, ready) {
            return Some(n);
        }
        *head += 1;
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
            let down = axis == 1 && !positive;
            if !sc.opaque[j] && v <= spread(old, sky, down, sc.filter[j]) {
                lv[j] = 0;
                work.push((j, v));
            } else {
                sc.queue.push_back(j);
            }
        }
    }
    None
}

/// 为被清零的格子和变化格重新找光源：发光体、范围外边界；
/// 变化格的邻居可能把光灌进来（方块变透明或不再过滤），一并排队。
fn reseed(
    sc: &mut LightScratch,
    sky: bool,
    (world, base, loaded): (&World, BlockPos, &[bool; 27]),
    removed: impl Iterator<Item = usize>,
    changed: &[usize],
) {
    let LightScratch {
        opaque,
        emit,
        filter,
        queue,
        ..
    } = sc;
    let lv = if sky { &mut sc.sky } else { &mut sc.block };
    for i in removed.chain(changed.iter().copied()) {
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
