//! Generates chunks on demand and reads map columns from them.
use mw_map_world::{BlockSource, WorldColumns};
use mw_maptile::{build_level0, Tile};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use mw_worldgen::{Palette, WorldGen};
use std::cell::RefCell;
use std::collections::HashMap;

/// Chunks kept in memory before the cache is dropped.
const CACHE_LIMIT: usize = 1500;
/// Height hint for the surface search. The generator's surface is far below
/// `HINT + 80`, so the search starts in air.
const HINT: i32 = 64;

struct Cache {
    gen: WorldGen,
    chunks: RefCell<HashMap<ChunkPos, Chunk>>,
    generated: RefCell<u32>,
    registry: Registry,
}

impl BlockSource for Cache {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let cp = p.chunk();
        let mut map = self.chunks.borrow_mut();
        if !map.contains_key(&cp) {
            if map.len() >= CACHE_LIMIT {
                map.clear();
            }
            map.insert(cp, self.gen.chunk(cp));
            *self.generated.borrow_mut() += 1;
        }
        Some(map[&cp].get(p.local()))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        &self.registry
    }
}

/// Preview of one seed.
pub struct Preview(Cache);

impl Preview {
    /// Sets up the generator for `seed`.
    pub fn new(seed: i64) -> Self {
        let mut registry = Registry::new();
        let palette = Palette::register(&mut registry).expect("the default palette registers");
        Preview(Cache {
            gen: WorldGen::standard(seed, palette),
            chunks: RefCell::new(HashMap::new()),
            generated: RefCell::new(0),
            registry,
        })
    }

    /// Level-0 tile `(tx, tz)`.
    pub fn tile(&mut self, tx: i32, tz: i32) -> Tile {
        build_level0(&WorldColumns(&self.0), tx, tz, HINT)
    }

    /// Chunks generated so far.
    pub fn generated(&self) -> u32 {
        *self.0.generated.borrow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_bytes_and_seeds_differ() {
        let a = Preview::new(7).tile(0, 0).encode();
        assert_eq!(a, Preview::new(7).tile(0, 0).encode());
        assert_ne!(a, Preview::new(8).tile(0, 0).encode());
        let t = Tile::decode(&a).unwrap();
        assert!(!t.is_blank(), "the spawn area has terrain");
    }
}
