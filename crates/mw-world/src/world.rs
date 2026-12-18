//! 世界：区块表、方块读写、变更事件和待重建网格的区块集合。

use std::collections::{BTreeSet, HashMap};

use crate::block::{BlockId, AIR};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};

/// 只读查询。未加载区块返回 `None`，调用方自行决定如何处理。
pub trait BlockAccess {
    fn block(&self, pos: BlockPos) -> Option<BlockId>;
}

/// 世界发出的事件，按发生顺序由 [`World::drain_events`] 取走。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    BlockChanged {
        pos: BlockPos,
        old: BlockId,
        new: BlockId,
    },
    ChunkLoaded(ChunkPos),
    ChunkUnloaded(ChunkPos),
}

/// 单个世界。同一时刻只应有一个写入者，见运行架构。
#[derive(Default)]
pub struct World {
    chunks: HashMap<ChunkPos, Chunk>,
    events: Vec<WorldEvent>,
    dirty: BTreeSet<ChunkPos>,
}

impl BlockAccess for World {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.chunks.get(&pos.chunk()).map(|c| c.get(pos.local()))
    }
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_loaded(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn loaded(&self) -> impl Iterator<Item = ChunkPos> + '_ {
        self.chunks.keys().copied()
    }

    /// 方块查询，未加载按空气处理。
    pub fn block_or_air(&self, pos: BlockPos) -> BlockId {
        self.block(pos).unwrap_or(AIR)
    }

    /// 写入方块，返回旧值。区块未加载时返回 `None` 且不改动。
    /// 内容变化时发出事件，并标记本区块及贴边的相邻区块需要重建网格。
    pub fn set_block(&mut self, pos: BlockPos, id: BlockId) -> Option<BlockId> {
        let chunk = self.chunks.get_mut(&pos.chunk())?;
        let old = chunk.set(pos.local(), id);
        if old != id {
            self.events
                .push(WorldEvent::BlockChanged { pos, old, new: id });
            self.mark_dirty_around(pos);
        }
        Some(old)
    }

    /// 放入整块区块（新生成或从存档读出）。同一位置已有区块时替换。
    pub fn insert_chunk(&mut self, pos: ChunkPos, chunk: Chunk) {
        self.chunks.insert(pos, chunk);
        self.events.push(WorldEvent::ChunkLoaded(pos));
        self.dirty.insert(pos);
        // 新区块会改变邻居边界面的遮挡，邻居也需重建。
        Face::ALL.iter().map(|&f| pos.neighbor(f)).for_each(|n| {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        });
    }

    /// 移出区块并交还内容，供调用方保存。
    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let chunk = self.chunks.remove(&pos)?;
        self.events.push(WorldEvent::ChunkUnloaded(pos));
        self.dirty.remove(&pos);
        Some(chunk)
    }

    fn mark_dirty_around(&mut self, pos: BlockPos) {
        let c = pos.chunk();
        self.dirty.insert(c);
        let l = pos.local();
        let edge = |v: u8, lo: Face, hi: Face| -> Option<Face> {
            if v == 0 {
                Some(lo)
            } else if v as i32 == CHUNK_SIZE - 1 {
                Some(hi)
            } else {
                None
            }
        };
        let faces = [
            edge(l.x, Face::NegX, Face::PosX),
            edge(l.y, Face::NegY, Face::PosY),
            edge(l.z, Face::NegZ, Face::PosZ),
        ];
        for f in faces.into_iter().flatten() {
            let n = c.neighbor(f);
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
    }

    /// 取走累积的事件。
    pub fn drain_events(&mut self) -> Vec<WorldEvent> {
        std::mem::take(&mut self.events)
    }

    /// 取走需要重建网格的区块，按坐标排序，结果与处理顺序无关。
    pub fn take_dirty(&mut self) -> Vec<ChunkPos> {
        std::mem::take(&mut self.dirty).into_iter().collect()
    }
}
