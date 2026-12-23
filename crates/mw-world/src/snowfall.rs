//! 下雪时地面慢慢积起薄雪。只依赖世界和方块属性，单机与服务端共用。
//!
//! 每过 [`SNOW_STEP_MS`]，轮到的区块柱（每 [`PERIOD`] 步一次，各柱错开）按种子抽 [`BATCH`]
//! 列；那一列最高的方块是整格实心、上面是空气、且所在处下雪时，在上面放一层
//! [`SNOW_LAYER`]。成批铺是为了少重建区块网格：任一步最多改动约十六分之一的区块柱。
//! 结果只取决于种子、步序号
//! 和世界内容。薄雪只积一层。没有降水时由 [`snowmelt`] 按同样的分批慢慢化掉（每个区块柱每
//! [`MELT_PERIOD`] 步一次）；脚下没了支撑时由支撑规则清掉。

use crate::support::supports;
use crate::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Precipitation, AIR, CHUNK_SIZE,
};
use mw_coord::{coord, hash_bits, Coord};
use std::collections::BTreeMap;

/// 薄雪层的方块名。
pub const SNOW_LAYER: &str = "base:snow_layer";
/// 两次铺雪之间的游戏毫秒。
pub const SNOW_STEP_MS: u64 = 1_000;
/// 一次推进最多补几步。
const CATCH_UP: u64 = 10;
/// 一个区块柱隔多少步轮到一次。
const PERIOD: u64 = 16;
/// 轮到时抽多少列。
const BATCH: u64 = 8;
/// 化雪比积雪慢：一个区块柱隔多少步轮到一次。
const MELT_PERIOD: u64 = 48;

/// 时钟从 `from_ms` 走到 `to_ms` 时该结算的步序号。
pub fn snow_steps(from_ms: u64, to_ms: u64) -> std::ops::Range<u64> {
    let end = to_ms / SNOW_STEP_MS + 1;
    let start = (from_ms / SNOW_STEP_MS + 1).max(end.saturating_sub(CATCH_UP));
    start.min(end)..end
}

/// 第 `step` 步要铺雪的格子与方块。`chunks` 是已加载的区块，`kind` 回答一列所在地区下什么。
pub fn snowfall(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    kind: impl Fn(Coord, Coord) -> Precipitation,
) -> Vec<(BlockPos, BlockId)> {
    let Some(layer) = registry.lookup(SNOW_LAYER) else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    for (x, z, low, high) in draws(seed, step, chunks, PERIOD) {
        let here = kind(x, z);
        if here == Precipitation::None {
            continue;
        }
        let top = (low..high)
            .rev()
            .map(|y| (y, world.block(BlockPos::new(x, y, z))))
            .find(|(_, b)| *b != Some(AIR));
        let Some((y, Some(ground))) = top else {
            continue;
        };
        let cell = (BlockPos::new(x, y + 1, z), layer);
        if world.block(cell.0) == Some(AIR)
            && supports(registry, ground)
            && here.at_height(y) == Precipitation::Snow
            && !cells.contains(&cell)
        {
            cells.push(cell);
        }
    }
    cells
}

/// 第 `step` 步要化掉的薄雪格子（写成空气）。只在没有降水时调用。
pub fn snowmelt(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
) -> Vec<(BlockPos, BlockId)> {
    let Some(layer) = registry.lookup(SNOW_LAYER) else {
        return Vec::new();
    };
    let mut cells = Vec::new();
    for (x, z, low, high) in draws(seed, step, chunks, MELT_PERIOD) {
        for y in low..high {
            let cell = (BlockPos::new(x, y, z), AIR);
            if world.block(cell.0) == Some(layer) && !cells.contains(&cell) {
                cells.push(cell);
            }
        }
    }
    cells
}

/// 这一步轮到的区块柱里抽出的列：`(x, z, 已加载的最低 y, 最高 y 之上)`。
fn draws(
    seed: u64,
    step: u64,
    chunks: impl IntoIterator<Item = ChunkPos>,
    period: u64,
) -> Vec<(Coord, Coord, Coord, Coord)> {
    // 每个区块柱已加载的最高与最低区块。
    let mut columns: BTreeMap<(Coord, Coord), (Coord, Coord)> = BTreeMap::new();
    for c in chunks {
        let span = columns.entry((c.x, c.z)).or_insert((c.y, c.y));
        *span = (span.0.min(c.y), span.1.max(c.y));
    }
    let size = coord(CHUNK_SIZE);
    let mut out = Vec::new();
    for ((cx, cz), (low, high)) in columns {
        let column = mix(seed ^ mix(u64::from(hash_bits(cx)) << 32 | u64::from(hash_bits(cz))));
        if column.wrapping_add(step) % period != 0 {
            continue;
        }
        for draw in 0..BATCH {
            let h = mix(column ^ mix(step * BATCH + draw));
            let x = cx * size + (h % size as u64) as Coord;
            let z = cz * size + ((h >> 32) % size as u64) as Coord;
            out.push((x, z, low * size, (high + 1) * size));
        }
    }
    out
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Aabb, BlockDef, Chunk, Registry, Shape, World};
    use std::sync::Arc;

    fn scene() -> (World, Registry, BlockId) {
        let mut reg = Registry::new();
        let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let mut layer = BlockDef::solid(SNOW_LAYER, 2);
        (layer.solid, layer.opaque) = (false, false);
        layer.shape = Shape::Boxes(Arc::from([Aabb::new([0, 0, 0], [32, 4, 32])]));
        let layer = reg.register(layer).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(BlockPos::new(x, 3, z), stone);
            }
        }
        (world, reg, layer)
    }

    fn fall(world: &mut World, reg: &Registry, steps: u64, kind: Precipitation) -> usize {
        let mut placed = 0;
        for step in 0..steps {
            let cells = snowfall(world, reg, 7, step, [ChunkPos::new(0, 0, 0)], |_, _| kind);
            placed += cells.len();
            for (p, b) in cells {
                world.set_block(p, b);
            }
        }
        placed
    }

    #[test]
    fn open_ground_in_cold_places_fills_up_slowly_with_one_layer() {
        let (mut world, reg, layer) = scene();
        let first = fall(&mut world, &reg, PERIOD, Precipitation::Snow);
        assert!((1..=BATCH as usize).contains(&first), "{first}");
        let after = fall(&mut world, &reg, 1200, Precipitation::Snow) + first;
        assert!((200..=256).contains(&after), "{after}");
        let count = |y| {
            (0..16)
                .flat_map(|x| (0..16).map(move |z| BlockPos::new(x, y, z)))
                .filter(|&p| world.block(p) == Some(layer))
                .count()
        };
        assert_eq!((count(4), count(5)), (after, 0));
    }

    #[test]
    fn layers_melt_slowly_once_the_sky_clears() {
        let (mut world, reg, layer) = scene();
        let laid = fall(&mut world, &reg, 1200, Precipitation::Snow);
        let left = |world: &World| {
            (0..16)
                .flat_map(|x| (0..16).map(move |z| BlockPos::new(x, 4, z)))
                .filter(|&p| world.block(p) == Some(layer))
                .count()
        };
        let melt = |world: &mut World, steps| {
            for step in 0..steps {
                for (p, b) in snowmelt(world, &reg, 7, step, [ChunkPos::new(0, 0, 0)]) {
                    world.set_block(p, b);
                }
            }
        };
        melt(&mut world, MELT_PERIOD);
        assert!(left(&world) >= laid - BATCH as usize);
        assert!(left(&world) < laid);
        melt(&mut world, 12_000);
        assert_eq!(left(&world), 0);
    }

    #[test]
    fn dry_and_rainy_places_get_no_snow() {
        for kind in [Precipitation::None, Precipitation::Rain] {
            let (mut world, reg, _) = scene();
            assert_eq!(fall(&mut world, &reg, 100, kind), 0);
        }
    }

    #[test]
    fn steps_are_counted_once_and_catch_up_is_bounded() {
        assert_eq!(snow_steps(0, 999), 1..1);
        assert_eq!(snow_steps(999, 1000), 1..2);
        assert_eq!(snow_steps(1000, 1500), 2..2);
        assert_eq!(snow_steps(0, 3000), 1..4);
        assert_eq!(snow_steps(0, 100_000).count(), 10);
    }
}
