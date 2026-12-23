//! 联机准星指着箱子：记下要问哪一只。

use super::tests::remote;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

#[test]
fn looking_at_a_chest_asks_for_it_and_shows_what_arrives() {
    let mut game = remote();
    let chest = game.registry.lookup("base:chest").unwrap();
    let at = BlockPos::new(2, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), chest);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.chest_lines(at).is_empty());
    assert_eq!(game.take_looked_chest(), Some(at));
    assert_eq!(game.take_looked_chest(), None);
}
