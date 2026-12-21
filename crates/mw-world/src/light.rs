//! 光照传播。天光与方块光各自泛洪：每走一格减 1，天光竖直向下且已满 15 时不衰减。
//! 不透明方块挡光；自身发光的方块在原地给出光源值。
//!
//! 默认实现 [`FloodLight`] 对每个脏区块重算以它为中心的 3×3×3 区块范围，
//! 范围外的光照当作固定边界。光最多传 15 格，小于区块边长，所以范围外不受影响，
//! 唯一的例外是天光竖直贯穿：范围边界上的值若变了，就把外侧区块再标为脏，逐块向下接力。
//! 结果与处理顺序无关。
//!
//! 编辑过的区块有“上次计算时的方块”作基线，走 `incremental` 的先移除再补光，结果与整区泛洪逐格一致；
//! 初次加载和边界光照待重算的区块没有基线，整区泛洪。

use std::cmp::Reverse;
use std::collections::BTreeMap;

mod estimate;
#[cfg(test)]
mod incr_tests;
mod incremental;
mod plain;
mod scratch;
mod seed;
pub use estimate::estimate_sky;
pub use plain::PlainLight;
use scratch::with_scratch;
use seed::{flood, seed_from_outside};

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
use crate::world::{LightData, World};

/// 光照引擎接口，可换成更快的增量实现。
pub trait LightEngine {
    /// 处理世界里所有待算光照的区块，并把光照有变的区块及其邻居标为待重建网格。
    /// 返回光照实际变化的区块数。
    fn update(&self, world: &mut World, registry: &dyn BlockRegistry) -> usize;
}

/// 区块范围边长（格）：中心区块加两侧各一个。
const N: usize = 3 * CHUNK_SIZE as usize;
const N3: usize = N * N * N;

fn idx(x: usize, y: usize, z: usize) -> usize {
    (y * N + z) * N + x
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FloodLight;

impl LightEngine for FloodLight {
    fn update(&self, world: &mut World, registry: &dyn BlockRegistry) -> usize {
        // 自上而下处理：上方先算好，天光向下接力时下方只需算一遍。
        let key = |c: ChunkPos| (Reverse(c.y), c.x, c.z);
        let mut pending: BTreeMap<(Reverse<i32>, i32, i32), ChunkPos> = BTreeMap::new();
        let mut changed_total = 0;
        loop {
            for c in world.take_light_dirty() {
                pending.insert(key(c), c);
            }
            let Some((_, c)) = pending.pop_first() else {
                return changed_total;
            };
            if !world.is_loaded(c) {
                continue;
            }
            for ch in relight_region(world, registry, c) {
                changed_total += 1;
                world.mark_mesh_dirty(ch);
                // 顶点光照在面角上平滑，会采样到棱角相邻的区块。
                ch.neighbors26()
                    .into_iter()
                    .for_each(|n| world.mark_mesh_dirty(n));
            }
        }
    }
}

/// 传播规则：沿方向走进一格后的光照。`filter` 是目标格的额外衰减（水等）。
fn spread(level: u8, sky: bool, down: bool, filter: u8) -> u8 {
    if level == 0 {
        0
    } else if sky && down && level == 15 {
        // 直射天光竖直向下不衰减，只扣额外的过滤。
        15 - filter.min(15)
    } else {
        level.saturating_sub(1 + filter)
    }
}

/// 一个区块范围的新光照，下标为 `x + 3z + 9y`（相对范围最小角的区块）。
pub struct RegionLight {
    /// 各区块的新光照，未加载的区块为 `None`。
    pub levels: [Option<LightData>; 27],
    /// 算光照时各区块的 [`World::light_revision`]，写回前与世界当前值核对。
    pub revisions: [u64; 27],
}

/// 同步重算 `center` 周围的 3×3×3 区块，返回光照改变的区块。
fn relight_region(
    world: &mut World,
    registry: &dyn BlockRegistry,
    center: ChunkPos,
) -> Vec<ChunkPos> {
    let result = compute_region(world, registry, center);
    apply_region(world, center, result)
}

/// 只读地算出 `center` 周围 3×3×3 区块的光照，不写回世界。
///
/// 计算只读范围内的方块，以及范围外一圈邻居区块已有的光照，所以可以在世界的快照上
/// 由别的线程运行，结果再用 [`apply_region`] 写回。
pub fn compute_region(
    world: &World,
    registry: &dyn BlockRegistry,
    center: ChunkPos,
) -> RegionLight {
    with_scratch(|sc| {
        let base_chunk = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
        let base = base_chunk.origin();
        let opaque = &mut sc.opaque;
        let emit = &mut sc.emit;
        let filter = &mut sc.filter;
        let mut loaded = [false; 27];
        for (n, is_loaded) in loaded.iter_mut().enumerate() {
            let cp = chunk_at(base_chunk, n);
            let Some(chunk) = world.chunk(cp) else {
                continue;
            };
            *is_loaded = true;
            let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
            if let Some(id) = chunk.uniform() {
                let (o, e, f) = (
                    registry.is_opaque(id),
                    registry.emission(id),
                    registry.light_filter(id),
                );
                for y in 0..16 {
                    for z in 0..16 {
                        let row = idx(ox, oy + y, oz + z);
                        opaque[row..row + 16].fill(o);
                        emit[row..row + 16].fill(e);
                        filter[row..row + 16].fill(f);
                    }
                }
                continue;
            }
            let mut last = (BlockId(u32::MAX), false, 0u8, 0u8);
            for (p, id) in chunk.iter() {
                if id != last.0 {
                    last = (
                        id,
                        registry.is_opaque(id),
                        registry.emission(id),
                        registry.light_filter(id),
                    );
                }
                let i = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
                opaque[i] = last.1;
                emit[i] = last.2;
                filter[i] = last.3;
            }
        }
        // 编辑过的区块只对变化格增量补光，其余（初次加载、边界光照待重算）整区泛洪。
        if let Some(changed) = incremental::changed_cells(world, registry, base_chunk, &loaded) {
            incremental::relight(sc, world, base, &loaded, &changed);
        } else {
            // 范围内全是不透明、不发光的方块时，没有光可传。
            let dark = (0..N3).all(|i| opaque[i] && emit[i] == 0);
            // 没有任何遮挡或过滤（水等会衰减天光）才可能整块 15。
            let open = !opaque.iter().any(|o| *o) && filter.iter().all(|f| *f == 0);
            let queue = &mut sc.queue;
            for (ch, lv) in [(&mut sc.sky, true), (&mut sc.block, false)] {
                if dark {
                    break;
                }
                queue.clear();
                if !lv {
                    for i in (0..N3).filter(|&i| emit[i] > 0) {
                        ch[i] = emit[i];
                        queue.push_back(i);
                    }
                }
                seed_from_outside(world, opaque, filter, ch, lv, base, &loaded, queue);
                // 全是空气、顶面天光已满：天光竖直向下不衰减，整个范围都是 15，无需泛洪。
                if lv && open && (0..N * N).all(|k| ch[idx(k % N, N - 1, k / N)] == 15) {
                    ch.fill(15);
                    continue;
                }
                flood(ch, opaque, filter, lv, queue);
            }
        }
        let mut out = RegionLight {
            levels: std::array::from_fn(|_| None),
            revisions: [0; 27],
        };
        for n in (0..27usize).filter(|&n| loaded[n]) {
            let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
            let mut data: LightData = Box::new([0u8; CHUNK_VOLUME]);
            for (i, v) in data.iter_mut().enumerate() {
                let p = LocalPos::from_index(i);
                let g = idx(ox + p.x as usize, oy + p.y as usize, oz + p.z as usize);
                *v = (sc.sky[g] << 4) | sc.block[g];
            }
            out.levels[n] = Some(data);
            out.revisions[n] = world.light_revision(chunk_at(base_chunk, n));
        }
        out
    })
}

/// 范围内下标 `n` 对应的区块。
fn chunk_at(base: ChunkPos, n: usize) -> ChunkPos {
    ChunkPos::new(
        base.x + (n % 3) as i32,
        base.y + (n / 9) as i32,
        base.z + ((n / 3) % 3) as i32,
    )
}

/// 把 [`compute_region`] 的结果原子写回已加载的区块，返回光照实际改变的区块。
/// 写入前先校验范围内全部 27 个区块的修订号均与当前世界匹配；任何一个过期就整份丢弃，
/// 不产生部分写入，并把 `center` 重新标为待算。
/// 与世界里现有光照比较：范围边界上的格子若有变化，外侧区块也要重算（天光向下接力）。
/// 范围里已卸载的区块直接忽略。
pub fn apply_region(world: &mut World, center: ChunkPos, levels: RegionLight) -> Vec<ChunkPos> {
    let base_chunk = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
    for (n, &rev) in levels.revisions.iter().enumerate() {
        let cp = chunk_at(base_chunk, n);
        if world.is_loaded(cp) && world.light_revision(cp) != rev {
            world.retry_light_dirty(center);
            return Vec::new();
        }
    }
    // 全部校验通过：此刻的方块就是这份光照对应的方块，记作下次增量的基线。
    for n in 0..27 {
        world.refresh_lit(chunk_at(base_chunk, n), n == 13);
    }
    let base = base_chunk.origin();
    let mut changed = Vec::new();
    let mut surface_changed: Vec<BlockPos> = Vec::new();
    for (n, data) in levels.levels.into_iter().enumerate() {
        let Some(data) = data else { continue };
        let cp = chunk_at(base_chunk, n);
        if !world.is_loaded(cp) {
            continue;
        }
        let (ox, oy, oz) = ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16);
        let old = world.light_chunk(cp).copied();
        if old.is_some_and(|o| o == *data) {
            continue;
        }
        changed.push(cp);
        // 只有范围最外层区块的外表面格子变化，才会波及范围外。
        if [n % 3, (n / 3) % 3, n / 9].iter().any(|&c| c != 1) {
            for (i, v) in data.iter().enumerate() {
                let p = LocalPos::from_index(i);
                let on_surface = [ox + p.x as usize, oy + p.y as usize, oz + p.z as usize]
                    .iter()
                    .any(|&c| c == 0 || c == N - 1);
                if on_surface && old.is_none_or(|o| o[i] != *v) {
                    surface_changed.push(base.offset([
                        (ox + p.x as usize) as i32,
                        (oy + p.y as usize) as i32,
                        (oz + p.z as usize) as i32,
                    ]));
                }
            }
        }
        world.set_light_chunk(cp, data);
    }
    for p in surface_changed {
        for f in Face::ALL {
            let q = p.neighbor(f);
            let rel = [q.x - base.x, q.y - base.y, q.z - base.z];
            if rel.iter().any(|&c| !(0..N as i32).contains(&c)) {
                world.mark_light_dirty(q.chunk());
            }
        }
    }
    changed
}
