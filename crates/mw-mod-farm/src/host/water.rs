//! 灌溉水源的采样：只访问灌溉范围内的坐标，区块未读入时按缓存与净变更修正。
//! 世界以 [`Grid`] 提供，单机和服务端各自实现，规则只有这一份。
use mw_world::coord;

use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

/// 灌溉半径（水平，含）。
pub const WATER_RADIUS: i32 = 4;

/// 采样所需的世界读数。
pub trait Grid {
    /// 已读入的区块；未读入返回 `None`。
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk>;
    /// 该方块编号是否是水（不含岩浆）。
    fn is_water(&self, block: BlockId) -> bool;
    /// 该方块编号是否不透明（遮挡露天光照）。默认透明，兼容既有实现。
    fn is_opaque(&self, _block: BlockId) -> bool {
        false
    }
    /// 该方块编号的发光等级（0~15）。默认不发光，兼容既有实现。
    fn light_emission(&self, _block: BlockId) -> u8 {
        0
    }
}

// 灌溉范围为 9 × 3 × 9，任一轴最多跨两个相邻区块。
// 用区块坐标的奇偶组合索引每块的水源数，每项至多 243。
/// 每个相邻区块内的水源数。
pub type Water = [u8; 8];
/// 无水。
pub const DRY: Water = [0; 8];
/// 未读入区块内的水源净变更：坐标到（原本是水，最后是水）。
pub type WaterChanges = BTreeMap<BlockPos, (bool, bool)>;

/// 已加载块可直接取最终样本。已卸载块只保留每个变化坐标的首次旧值和最后新值。
pub fn water_changes(
    grid: &dyn Grid,
    events: &[WorldEvent],
    dirty: &mut BTreeSet<ChunkPos>,
) -> WaterChanges {
    let mut changes = WaterChanges::new();
    for event in events {
        match *event {
            WorldEvent::ChunkLoaded(chunk) => {
                dirty.insert(chunk);
            }
            WorldEvent::BlockChanged { pos, old, new } => {
                let (before, after) = (grid.is_water(old), grid.is_water(new));
                if before == after {
                    continue;
                }
                dirty.insert(pos.chunk());
                if grid.chunk(pos.chunk()).is_none() {
                    changes.entry(pos).or_insert((before, after)).1 = after;
                }
            }
            WorldEvent::ChunkUnloaded(_) => {}
        }
    }
    changes
}

fn bounds(pos: BlockPos) -> (BlockPos, BlockPos) {
    (
        BlockPos::new(
            pos.x.saturating_sub(coord(WATER_RADIUS)),
            pos.y.saturating_sub(1),
            pos.z.saturating_sub(coord(WATER_RADIUS)),
        ),
        BlockPos::new(
            pos.x.saturating_add(coord(WATER_RADIUS)),
            pos.y.saturating_add(1),
            pos.z.saturating_add(coord(WATER_RADIUS)),
        ),
    )
}

fn neighbors(near: BlockPos, far: BlockPos) -> impl Iterator<Item = ChunkPos> {
    let (a, b) = (near.chunk(), far.chunk());
    (a.x..=b.x).flat_map(move |x| {
        (a.y..=b.y).flat_map(move |y| (a.z..=b.z).map(move |z| ChunkPos::new(x, y, z)))
    })
}

/// 灌溉范围覆盖了任一脏区块。
pub fn source_changed(pos: BlockPos, dirty: &BTreeSet<ChunkPos>) -> bool {
    let (near, far) = bounds(pos);
    !dirty.is_empty() && neighbors(near, far).any(|chunk| dirty.contains(&chunk))
}

fn for_each_region(pos: BlockPos, mut visit: impl FnMut(ChunkPos, usize, BlockPos, BlockPos, u8)) {
    let (near, far) = bounds(pos);
    for chunk in neighbors(near, far) {
        let slot = ((chunk.x & 1) | ((chunk.y & 1) << 1) | ((chunk.z & 1) << 2)) as usize;
        let origin = chunk.origin();
        let end = origin.offset([CHUNK_SIZE - 1; 3]);
        let a = BlockPos::new(
            near.x.max(origin.x),
            near.y.max(origin.y),
            near.z.max(origin.z),
        );
        let b = BlockPos::new(far.x.min(end.x), far.y.min(end.y), far.z.min(end.z));
        let capacity = (b.x - a.x + 1) * (b.y - a.y + 1) * (b.z - a.z + 1);
        visit(chunk, slot, a, b, capacity as u8);
    }
}

/// 计数不超过该格灌溉范围各区块的容量。
pub fn valid_water(pos: BlockPos, water: Water) -> bool {
    let mut limits = DRY;
    for_each_region(pos, |_, slot, _, _, capacity| limits[slot] = capacity);
    water.into_iter().zip(limits).all(|(n, limit)| n <= limit)
}

/// 只访问灌溉范围内的坐标。缺失块按本批编辑的净差修正，不能把卸载视为移水。
pub fn sample_water(
    grid: &dyn Grid,
    pos: BlockPos,
    mut water: Water,
    changes: &WaterChanges,
) -> Water {
    for_each_region(pos, |chunk, slot, a, b, capacity| {
        let loaded = grid.chunk(chunk);
        if loaded.is_none() && changes.is_empty() {
            return;
        }
        let mut count = if loaded.is_some() {
            0
        } else {
            i16::from(water[slot])
        };
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                for x in a.x..=b.x {
                    let p = BlockPos::new(x, y, z);
                    if let Some(data) = loaded {
                        count += i16::from(grid.is_water(data.get(p.local())));
                    } else if let Some(&(before, after)) = changes.get(&p) {
                        count += i16::from(after) - i16::from(before);
                    }
                }
            }
        }
        water[slot] = count.clamp(0, i16::from(capacity)) as u8;
    });
    water
}
