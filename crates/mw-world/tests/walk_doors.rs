//! 薄门对移动的挡法：关着按自己的盒子，开着不挡。

use mw_world::state::Aabb;
use mw_world::walk::walk_boxes;
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, LocalPos, Registry, World};

#[test]
fn a_closed_door_is_a_slab_and_an_open_one_blocks_nothing() {
    let mut reg = Registry::new();
    let shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    let mut ids = Vec::new();
    for name in ["base:door_wood", "base:door_wood_open"] {
        let id = reg.register(BlockDef::solid(name, 1)).unwrap();
        reg.set_shape(id, shape.clone()).unwrap();
        ids.push(id);
    }
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), ids[0]);
    chunk.set(LocalPos::new(1, 0, 0), ids[1]);
    let mut world = World::default();
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    let at = |x| walk_boxes(&world, &reg, BlockPos::new(x, 0, 0));
    assert_eq!(at(0), Some(vec![Aabb::new([0, 0, 0], [32, 32, 6])]));
    assert_eq!(at(1), Some(Vec::new()));
}
