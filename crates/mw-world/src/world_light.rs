//! 世界的光照脏标记、修订号与网格脏标记方法。

use std::sync::Arc;

use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, CHUNK_SIZE};
use crate::light_rows::LightRows;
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

    /// 标记区块待重算光照（未加载时忽略）。原因不是方块编辑（例如邻居的边界光照变了），
    /// 所以丢弃编辑基线，下次整体重算。
    pub fn mark_light_dirty(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            self.lit.remove(&pos);
            self.light_dirty.insert(pos);
        }
    }

    /// 重排一次被丢弃的光照任务：保留编辑基线，仍可增量。
    pub(crate) fn retry_light_dirty(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            self.light_dirty.insert(pos);
        }
    }

    /// 区块放入后，或邻区光照上次变化后，是否已经算过自己的光照。为假的区块都在待算之列。
    pub fn light_settled(&self, pos: ChunkPos) -> bool {
        self.lit.contains_key(&pos)
    }

    /// 区块参与上次光照计算时的方块内容。
    pub(crate) fn lit_chunk(&self, pos: ChunkPos) -> Option<&Arc<Chunk>> {
        self.lit.get(&pos)
    }

    /// 光照写回后更新编辑基线：`force` 为真时无条件记录（写回的中心区块），
    /// 否则只刷新本来就有基线的区块。
    pub(crate) fn refresh_lit(&mut self, pos: ChunkPos, force: bool) {
        if let Some(c) = self.chunks.get(&pos) {
            if force || self.lit.contains_key(&pos) {
                self.lit.insert(pos, Arc::clone(c));
            }
        }
    }

    /// 读取区块光照。
    pub fn light_chunk(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.light.get(&pos).map(|d| &**d)
    }

    /// 写入一个区块的光照。区块未加载时忽略。
    pub fn set_light_chunk(&mut self, pos: ChunkPos, data: LightData) {
        self.store_light(pos, Arc::new(LightRows::new(&data)));
    }

    /// 写入已按行去重的光照，内容有变时更新修订号。区块未加载时忽略。
    pub(crate) fn store_light(&mut self, pos: ChunkPos, data: Arc<LightRows>) {
        if self.chunks.contains_key(&pos) {
            if self.light.get(&pos) != Some(&data) {
                self.bump_light_revision(pos);
            }
            self.light.insert(pos, data);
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

    /// 一格方块变了：标记本区块，以及会采样到这一格的贴边相邻区块需要重建网格。
    pub(crate) fn mark_dirty_around(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        self.dirty.insert(c);
        let l = pos.local();
        // 每个轴上：落在区块边缘的方块，其环境遮蔽会被该方向上的邻居区块采样到。
        let reach = |v: u8| -> Vec<i32> {
            let mut r = vec![0];
            if v == 0 {
                r.push(-1);
            } else if v as i32 == CHUNK_SIZE - 1 {
                r.push(1);
            }
            r
        };
        for dx in reach(l.x) {
            for dy in reach(l.y) {
                for dz in reach(l.z) {
                    let n = ChunkPos::new(c.x + dx, c.y + dy, c.z + dz);
                    if n != c && self.chunks.contains_key(&n) {
                        self.dirty.insert(n);
                    }
                }
            }
        }
    }
}
