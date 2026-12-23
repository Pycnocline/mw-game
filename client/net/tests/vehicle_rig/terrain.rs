//! 联机载具测试的地形：石头平地上的小车和一条水道。
use super::{MILL, TRUNK};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;

pub const FLOOR: i32 = 4;
pub const CORE: BlockPos = BlockPos { x: 8, y: 7, z: 9 };

pub fn chunks() -> Vec<ChunkPos> {
    let row = |z| (-1..=1).map(move |x| ChunkPos::new(x, 0, z));
    (-6..=5).flat_map(row).collect()
}

/// 东边是一条南北向、一格深的水道，石头平地上停着一辆朝北的小车，后半截是能站人的平板。
pub fn terrain(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let id = |name: &str| blocks.lookup(name).unwrap();
    let mut all: BTreeMap<ChunkPos, Chunk> = BTreeMap::new();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        for x in 0..16 {
            for z in 0..16 {
                let bed = if c.x == 1 { "base:water" } else { "base:stone" };
                chunk.set(BlockPos::new(x, FLOOR, z).local(), id(bed));
                chunk.set(BlockPos::new(x, FLOOR - 1, z).local(), id("base:stone"));
            }
        }
    }
    let mut put = |d: [i32; 3], block| {
        let p = CORE.offset(d);
        all.entry(p.chunk()).or_default().set(p.local(), block);
    };
    for x in -1..=1 {
        for z in -3..=3 {
            put([x, -1, z], id("base:planks"));
        }
    }
    for x in [-2, 2] {
        for z in [-3, 3] {
            put([x, -1, z], id("base:planks"));
            put([x, -2, z], id("base:vehicle_wheel"));
        }
    }
    // 车尾甲板上多放一块木板，挖下来正好掉在甲板上。
    put([1, 0, 3], id("base:planks"));
    put(TRUNK, id("base:chest"));
    put(MILL, id("base:crusher"));
    put([0, 0, -2], id("base:vehicle_engine"));
    put(
        [0, 0, 0],
        blocks.variant(id("base:vehicle_core"), 2).unwrap(),
    );
    all
}
