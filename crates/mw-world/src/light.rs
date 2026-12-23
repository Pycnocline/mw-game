//! 光照传播。天光与方块光各自泛洪：每走一格减 1，天光竖直向下且已满 15 时不衰减。
//! 不透明方块挡光；自身发光的方块在原地给出光源值。
//!
//! 默认实现 [`FloodLight`] 对每个脏区块重算以它为中心的 3×3×3 区块范围，
//! 范围外的光照当作固定边界。光最多传 15 格，小于区块边长，所以范围外不受影响，
//! 唯一的例外是天光竖直贯穿：范围边界上的值若变了，就把外侧区块再标为脏，逐块向下接力。
//! 结果与处理顺序无关。
//!
//! 编辑过的区块有“上次计算时的方块”作基线，走 `incremental` 的先移除再补光，结果与整区泛洪逐格一致，
//! 而且只载入光照真正走到的区块，其余区块不读也不写；
//! 初次加载和边界光照待重算的区块没有基线，整区泛洪。

use mw_coord::Coord;
use std::cmp::Reverse;
use std::collections::BTreeMap;

mod apply;
mod estimate;
#[cfg(test)]
mod incr_tests;
mod incremental;
mod open;
mod plain;
mod scratch;
mod seed;
pub use apply::apply_region;
pub use estimate::estimate_sky;
pub use open::estimate_open;
pub use plain::PlainLight;
use scratch::{with_scratch, LightScratch};
use seed::{flood, seed_from_outside};

use crate::block::BlockRegistry;
use crate::coords::{ChunkPos, CHUNK_SIZE};
use crate::light_rows::LightRows;
use crate::world::World;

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

/// 默认光照引擎：对脏区块重算周围 3×3×3 区块范围的光照，见模块说明。
#[derive(Clone, Copy, Debug, Default)]
pub struct FloodLight;

impl LightEngine for FloodLight {
    fn update(&self, world: &mut World, registry: &dyn BlockRegistry) -> usize {
        // 自上而下处理：上方先算好，天光向下接力时下方只需算一遍。
        let key = |c: ChunkPos| (Reverse(c.y), c.x, c.z);
        let mut pending: BTreeMap<(Reverse<Coord>, Coord, Coord), ChunkPos> = BTreeMap::new();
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
    /// 各区块的新光照。未加载，或与算时世界里已存的光照相同的区块为 `None`。
    pub levels: [Option<LightRows>; 27],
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
    let base = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
    let loaded: [bool; 27] = std::array::from_fn(|n| world.is_loaded(chunk_at(base, n)));
    with_scratch(|sc| {
        // 编辑过的区块只对变化格增量补光，其余（初次加载、边界光照待重算）整区泛洪。
        let touched = match incremental::changed_cells(world, registry, base, &loaded) {
            Some(changed) => incremental::relight(sc, (world, registry), base, &loaded, &changed),
            None => {
                flood_all(sc, world, registry, base, &loaded);
                [true; 27]
            }
        };
        let mut out = RegionLight {
            levels: std::array::from_fn(|_| None),
            revisions: [0; 27],
        };
        for n in (0..27usize).filter(|&n| loaded[n]) {
            let pos = chunk_at(base, n);
            out.revisions[n] = world.light_revision(pos);
            if !touched[n] {
                continue;
            }
            let cells = sc.light_cells(n);
            let same = |old: &LightRows| {
                let mut rows = cells.chunks_exact(16).enumerate();
                rows.all(|(r, row)| old.row(r) == row)
            };
            if !world.light_chunk(pos).is_some_and(same) {
                out.levels[n] = Some(LightRows::new(&cells));
            }
        }
        out
    })
}

/// 整区泛洪：载入全部 27 个区块，从发光体和范围外边界算起，不看已存的光照。
fn flood_all(
    sc: &mut LightScratch,
    world: &World,
    registry: &dyn BlockRegistry,
    base: ChunkPos,
    loaded: &[bool; 27],
) {
    (0..27).for_each(|n| sc.load_blocks(world, registry, base, n));
    sc.clear_light();
    let (opaque, emit, filter) = (&sc.opaque, &sc.emit, &sc.filter);
    // 范围内全是不透明、不发光的方块时，没有光可传。
    if (0..N3).all(|i| opaque[i] && emit[i] == 0) {
        return;
    }
    // 没有任何遮挡或过滤（水等会衰减天光）才可能整块 15。
    let open = !opaque.iter().any(|o| *o) && filter.iter().all(|f| *f == 0);
    let queue = &mut sc.queue;
    for (ch, sky) in [(&mut sc.sky, true), (&mut sc.block, false)] {
        queue.clear();
        if !sky {
            for i in (0..N3).filter(|&i| emit[i] > 0) {
                ch[i] = emit[i];
                queue.push_back(i);
            }
        }
        seed_from_outside(world, opaque, filter, ch, sky, base.origin(), loaded, queue);
        // 全是空气、顶面天光已满：天光竖直向下不衰减，整个范围都是 15，无需泛洪。
        if sky && open && (0..N * N).all(|k| ch[idx(k % N, N - 1, k / N)] == 15) {
            ch.fill(15);
            continue;
        }
        let missing = flood::<false>(ch, opaque, filter, sky, &[true; 27], queue);
        debug_assert!(missing.is_none(), "整区已全部载入");
    }
}

/// 范围内第 `n` 个区块最小角的范围内坐标 `(x, y, z)`。
fn origin(n: usize) -> (usize, usize, usize) {
    ((n % 3) * 16, (n / 9) * 16, ((n / 3) % 3) * 16)
}

/// 范围内下标 `n` 对应的区块。
fn chunk_at(base: ChunkPos, n: usize) -> ChunkPos {
    ChunkPos::new(
        base.x + (n % 3) as Coord,
        base.y + (n / 9) as Coord,
        base.z + ((n / 3) % 3) as Coord,
    )
}
