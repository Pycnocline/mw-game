//! 准星按方块实际形状点选：空隙处穿过去点到后面。

use glam::{IVec3, Vec3};
use mw_player::{raycast, WorldView};
use mw_world::state::Aabb;
use mw_world::{fills_cell, BlockDef, BlockPos, Chunk, ChunkPos, Registry, World};

fn setup() -> (World, Registry) {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("t:stone", 0)).unwrap();
    let mut thin = BlockDef::solid("t:post", 0);
    thin.opaque = false;
    thin.shape = reg.intern_shape(vec![Aabb::new([12, 0, 12], [20, 32, 20])]);
    let post = reg.register(thin).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    world.set_block(BlockPos::new(2, 0, 0), post);
    world.set_block(BlockPos::new(4, 0, 0), stone);
    assert!(!fills_cell(&reg, post) && fills_cell(&reg, stone));
    (world, reg)
}

#[test]
fn ray_passes_beside_a_thin_block_and_hits_the_one_behind() {
    let (world, reg) = setup();
    let view = WorldView::new(&world, &reg);
    let hit = raycast(&view, Vec3::new(0.5, 0.5, 0.1), Vec3::X, 8.0).unwrap();
    assert_eq!(hit.cell, IVec3::new(4, 0, 0));
}

#[test]
fn ray_hits_the_thin_block_on_its_own_face() {
    let (world, reg) = setup();
    let view = WorldView::new(&world, &reg);
    let hit = raycast(&view, Vec3::new(0.5, 0.5, 0.5), Vec3::X, 8.0).unwrap();
    assert_eq!(hit.cell, IVec3::new(2, 0, 0));
    assert_eq!(hit.normal, IVec3::NEG_X);
    assert!((hit.distance - (2.375 - 0.5)).abs() < 1e-4);
    // 触达距离按实际表面算。
    assert!(raycast(&view, Vec3::new(0.5, 0.5, 0.5), Vec3::X, 1.7).is_none());
}
