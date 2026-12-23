//! 宿主的只读视图，以及推进期间叠在视图之上的暂存格子。

use mw_world::{coord, BlockId, BlockPos, BlockRegistry, Coord, CHUNK_SIZE, CHUNK_VOLUME};
use std::collections::BTreeMap;

/// 方块世界坐标，与地形域的 `BlockPos` 相同。
pub type Pos = [Coord; 3];

/// 物理读到的世界。服务端取自快照，单机取自借用的世界。
pub trait PhysicsRead {
    /// 方块编号；区块未加载返回 `None`。
    fn block(&self, pos: Pos) -> Option<BlockId>;
    /// 方块与流体注册表，提供实心、流体、下落、需支撑等属性。
    fn registry(&self) -> &dyn BlockRegistry;
    /// 这个区块里出现过的方块种类（可以多不能少）；区块未加载或视图不提供时返回 `None`。
    ///
    /// 区块载入时用来跳过不含流体、下落或需支撑方块的区块，免去逐格扫描。
    /// 默认不提供，调用方按逐格扫描处理。
    fn chunk_blocks(&self, _chunk: Pos) -> Option<Vec<BlockId>> {
        None
    }
    /// 按线性下标（先 x，再 z，再 y）依次给出整个区块的方块；未加载时什么都不给。
    ///
    /// 默认逐格调用 [`Self::block`]；宿主能直接拿到区块时应当覆盖，省去每格查一次区块表。
    fn each_block(&self, chunk: Pos, f: &mut dyn FnMut(usize, BlockId)) {
        let o = chunk.map(|c| c * coord(CHUNK_SIZE));
        for i in 0..CHUNK_VOLUME {
            let n = i as i32;
            let p = [
                o[0] + coord(n & 15),
                o[1] + coord(n >> 8),
                o[2] + coord((n >> 4) & 15),
            ];
            if let Some(b) = self.block(p) {
                f(i, b);
            }
        }
    }
}

pub(crate) fn bp(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

pub(crate) fn arr(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

/// 视图加本次推进已拟议的写入。后一步看得到前一步的结果。
pub(crate) struct Cells<'a> {
    view: &'a dyn PhysicsRead,
    over: BTreeMap<Pos, BlockId>,
}

impl<'a> Cells<'a> {
    pub(crate) fn new(view: &'a dyn PhysicsRead) -> Self {
        Self::with_over(view, BTreeMap::new())
    }

    pub(crate) fn with_over(view: &'a dyn PhysicsRead, over: BTreeMap<Pos, BlockId>) -> Self {
        Self { view, over }
    }

    pub(crate) fn block(&self, p: BlockPos) -> Option<BlockId> {
        let a = arr(p);
        self.view
            .block(a)
            .map(|b| self.over.get(&a).copied().unwrap_or(b))
    }

    pub(crate) fn reg(&self) -> &'a dyn BlockRegistry {
        self.view.registry()
    }

    /// 区块里是否可能有满足 `wanted` 的方块，含本次推进已拟议的写入：
    /// 视图不提供种类时按“可能有”处理。
    pub(crate) fn chunk_may_have(&self, chunk: Pos, wanted: impl Fn(BlockId) -> bool) -> bool {
        self.view
            .chunk_blocks(chunk)
            .is_none_or(|blocks| blocks.into_iter().any(&wanted))
            || self.proposed_in(chunk).any(|(_, b)| wanted(b))
    }

    fn proposed_in(&self, chunk: Pos) -> impl Iterator<Item = (Pos, BlockId)> + '_ {
        let low = chunk[0] * coord(CHUNK_SIZE);
        let slab =
            [low, Coord::MIN, Coord::MIN]..=[low + coord(CHUNK_SIZE - 1), Coord::MAX, Coord::MAX];
        self.over
            .range(slab)
            .filter(move |(p, _)| p[1] >> 4 == chunk[1] && p[2] >> 4 == chunk[2])
            .map(|(&p, &b)| (p, b))
    }

    /// 按线性下标依次给出整个区块的方块，含本次推进已拟议的写入。
    pub(crate) fn each_block(&self, chunk: Pos, f: &mut dyn FnMut(usize, BlockId)) {
        if self.over.is_empty() {
            return self.view.each_block(chunk, f);
        }
        let o = chunk.map(|c| c * coord(CHUNK_SIZE));
        self.view.each_block(chunk, &mut |i, b| {
            let n = i as i32;
            let p = [
                o[0] + coord(n & 15),
                o[1] + coord(n >> 8),
                o[2] + coord((n >> 4) & 15),
            ];
            f(i, self.over.get(&p).copied().unwrap_or(b));
        });
    }

    /// 写入一格；未加载或没有变化返回 `false`。
    pub(crate) fn set(&mut self, p: BlockPos, id: BlockId) -> bool {
        if self.block(p).is_none_or(|cur| cur == id) {
            return false;
        }
        self.over.insert(arr(p), id);
        true
    }

    /// 与视图不同的最终写入，按位置升序。
    pub(crate) fn into_sets(self) -> Vec<(Pos, BlockId)> {
        let view = self.view;
        self.over
            .into_iter()
            .filter(|(p, b)| view.block(*p) != Some(*b))
            .collect()
    }
}
