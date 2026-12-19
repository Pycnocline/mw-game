//! 世界的光照脏标记、修订号与网格脏标记方法。

use std::sync::Arc;

use crate::coords::{ChunkPos, CHUNK_VOLUME};
use crate::world::{LightData, World};

impl World {
    /// 取走需要重算光照的区块。
    pub fn take_light_dirty(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.light_dirty).into_iter().collect()
    }

    /// 区块是否待重算光照。
    pub fn light_dirty(&self, pos: ChunkPos) -> bool {
        self.light_dirty.contains(&pos)
    }

    /// 标记区块待重算光照（未加载时忽略）。
    pub fn mark_light_dirty(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            self.light_dirty.insert(pos);
        }
    }

    /// 读取区块光照数组。
    pub fn light_chunk(&self, pos: ChunkPos) -> Option<&[u8; CHUNK_VOLUME]> {
        self.light.get(&pos).map(|d| &**d)
    }

    /// 写入一个区块的光照。区块未加载时忽略。
    pub fn set_light_chunk(&mut self, pos: ChunkPos, data: LightData) {
        if self.chunks.contains_key(&pos) {
            if self.light.get(&pos).is_none_or(|old| **old != *data) {
                self.bump_light_revision(pos);
            }
            self.light.insert(pos, Arc::new(*data));
        }
    }

    /// 区块光照的输入修订号：方块改动、区块放入或光照被写入都会换一个新值，
    /// 区块不在世界里时为 0。后台算出的光照带着算时的修订号，写回前核对，不一致就丢弃重算。
    pub fn light_revision(&self, pos: ChunkPos) -> u64 {
        self.light_rev.get(&pos).copied().unwrap_or(0)
    }

    /// 设定修订号。只用于把快照的修订号对齐到源世界。
    pub fn set_light_revision(&mut self, pos: ChunkPos, rev: u64) {
        if self.chunks.contains_key(&pos) {
            self.light_rev.insert(pos, rev);
        }
    }

    pub(crate) fn bump_light_revision(&mut self, pos: ChunkPos) {
        self.rev_counter += 1;
        self.light_rev.insert(pos, self.rev_counter);
    }

    /// 标记区块网格需要重建（光照变化时用）。
    pub fn mark_mesh_dirty(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            self.dirty.insert(pos);
        }
    }
}
