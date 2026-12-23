//! 测试共用的方块表和内存存储。
#![allow(dead_code)]
use mw_save::{SaveError, StateStore};
use mw_world::{coord, BlockId, BlockPos, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

pub fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

/// 按给出的次序登记方块。
pub fn registry(names: &[&str]) -> Registry {
    let mut r = Registry::new();
    for name in names {
        r.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    r
}

/// 原点四周各一个区块的空世界。
pub fn world() -> World {
    let mut w = World::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                w.insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
    }
    w.drain_events();
    w
}

pub const STONE: BlockId = BlockId(1);
pub const BOX: BlockId = BlockId(2);

#[derive(Default)]
pub struct Memory(pub BTreeMap<String, Vec<u8>>);

impl StateStore for Memory {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
    fn remove_state(&mut self, domain: &str) -> Result<(), SaveError> {
        self.0.remove(domain);
        Ok(())
    }
}
