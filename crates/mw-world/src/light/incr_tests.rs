//! 增量光照的适用条件：哪些情形走增量，哪些必须整区泛洪。

use super::incremental::changed_cells;
use super::{FloodLight, LightEngine};
use crate::block::{BlockDef, BlockId, Registry};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos};
use crate::world::World;
use mw_coord::coord;

const STONE: BlockId = BlockId(1);

fn setup() -> (Registry, World) {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let mut w = World::new();
    for y in -1..=1 {
        for z in -1..=1 {
            for x in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    FloodLight.update(&mut w, &reg);
    (reg, w)
}

fn changed(w: &World, reg: &Registry) -> Option<Vec<usize>> {
    changed_cells(w, reg, ChunkPos::new(-1, -1, -1), &[true; 27])
}

#[test]
fn only_edited_cells_are_reported_after_settling() {
    let (reg, mut w) = setup();
    assert_eq!(changed(&w, &reg), Some(vec![]), "稳定后没有待处理的编辑");
    w.set_block_with(BlockPos::new(3, 3, 3), STONE, &reg);
    assert_eq!(changed(&w, &reg).map(|c| c.len()), Some(1));
    // 光学属性没变的编辑不算。
    w.set_block_with(BlockPos::new(3, 3, 3), STONE, &reg);
    FloodLight.update(&mut w, &reg);
    assert_eq!(changed(&w, &reg), Some(vec![]));
}

#[test]
fn chunks_without_a_baseline_force_a_full_flood() {
    let (reg, mut w) = setup();
    w.mark_light_dirty(ChunkPos::new(1, 0, 0));
    assert_eq!(changed(&w, &reg), None, "边界光照待重算的区块没有基线");
    FloodLight.update(&mut w, &reg);
    assert!(changed(&w, &reg).is_some());
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    assert_eq!(changed(&w, &reg), None, "新放入的区块没有基线");
}

#[test]
fn bulk_changes_fall_back_to_full_flood() {
    let (reg, mut w) = setup();
    for i in 0..=super::incremental::MAX_CHANGED as i32 {
        let p = BlockPos::new(coord(i % 32 - 16), coord(i / 32 % 32 - 16), coord(i / 1024));
        w.set_block_with(p, STONE, &reg);
    }
    assert_eq!(changed(&w, &reg), None);
}

#[test]
fn many_changes_stay_incremental_only_when_packed_together() {
    let (reg, mut w) = setup();
    // 跨区块边界的一整块 12×12×12，算一次开挖或回填。
    for i in 0..1728 {
        let p = BlockPos::new(i % 12 - 6, i / 12 % 12 - 6, i / 144 - 6);
        w.set_block_with(p, STONE, &reg);
    }
    assert_eq!(changed(&w, &reg).map(|c| c.len()), Some(1728));
    // 同样多的格子铺成一大片顶盖。
    let (reg, mut w) = setup();
    for i in 0..1728 {
        w.set_block_with(BlockPos::new(i % 48 - 16, 20, i / 48 - 16), STONE, &reg);
    }
    assert_eq!(changed(&w, &reg), None);
}
