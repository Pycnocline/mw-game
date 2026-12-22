//! 吸物箱、展示箱在管道眼里的身份。

use super::*;
use mw_world::{BlockRegistry, Chunk, ChunkPos, Registry};
use std::sync::Arc;

#[test]
fn vacuum_is_a_real_chest_but_not_a_pipe_endpoint() {
    let mut registry = Registry::new();
    mw_content::logistics_blocks::register_logistics_blocks(&mut registry).unwrap();
    let vacuum = registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap();
    let display = registry.lookup("base:chest_display").unwrap();
    let at = BlockPos::new(1, 2, 3);
    let other = at.offset([1, 0, 0]);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    world.set_block(at, vacuum).unwrap();
    world.set_block(other, display).unwrap();
    let mut chests = Chests::new(&registry, Arc::new(crate::default_items().unwrap().0));
    let mut adapter = ChestsAdapter {
        chests: &mut chests,
        ports: Default::default(),
        vacuum: Some(vacuum),
        furnaces: None,
    };
    adapter.vacuum_chest(&world, at);
    assert!(adapter.chest_identity(at).is_some());
    assert!(!adapter.is_chest_block(&world, at));
    assert!(adapter.chest_endpoint(&world, at).is_none());
    assert!(adapter.is_chest_block(&world, other));
    let (identity, _) = adapter.chest_endpoint(&world, other).unwrap();
    world.remove_chunk(other.chunk());
    assert_eq!(adapter.chest_endpoint(&world, other).unwrap().0, identity);
}
