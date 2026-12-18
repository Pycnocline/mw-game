use mw_world::{BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, World, AIR, CHUNK_VOLUME};

fn world() -> World {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(BlockId(3)));
    w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(BlockId(4)));
    w.insert_chunk(ChunkPos::new(9, 0, 0), Chunk::filled(BlockId(5)));
    let mut light = Box::new([0u8; CHUNK_VOLUME]);
    light[0] = 0xF3;
    w.set_light_chunk(ChunkPos::new(0, 0, 0), light);
    w
}

#[test]
fn sharing_collects_only_the_range_and_reads_like_the_world() {
    let w = world();
    let parts = w.share_around(ChunkPos::new(0, 0, 0), 1);
    assert_eq!(parts.len(), 2, "the chunk 9 away is outside the range");
    let mini = World::from_shared(parts);
    for p in [BlockPos::new(1, 2, 3), BlockPos::new(20, 0, 0)] {
        assert_eq!(mini.block(p), w.block(p));
    }
    assert_eq!(
        mini.light(BlockPos::new(0, 0, 0)),
        w.light(BlockPos::new(0, 0, 0))
    );
    assert_eq!(
        mini.light_revision(ChunkPos::new(0, 0, 0)),
        w.light_revision(ChunkPos::new(0, 0, 0))
    );
    assert_eq!(mini.block(BlockPos::new(150, 0, 0)), None);
}

#[test]
fn writing_after_sharing_leaves_the_shared_copy_untouched() {
    let mut w = world();
    let mini = World::from_shared(w.share_around(ChunkPos::new(0, 0, 0), 1));
    w.set_block(BlockPos::new(1, 2, 3), AIR);
    assert_eq!(w.block(BlockPos::new(1, 2, 3)), Some(AIR));
    assert_eq!(mini.block(BlockPos::new(1, 2, 3)), Some(BlockId(3)));
}

#[test]
fn removing_a_shared_chunk_still_returns_its_content() {
    let mut w = world();
    let mini = World::from_shared(w.share_around(ChunkPos::new(0, 0, 0), 1));
    let chunk = w.remove_chunk(ChunkPos::new(0, 0, 0)).unwrap();
    assert_eq!(chunk, Chunk::filled(BlockId(3)));
    assert_eq!(mini.block(BlockPos::new(0, 0, 0)), Some(BlockId(3)));
}
