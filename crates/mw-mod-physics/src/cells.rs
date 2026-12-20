//! 宿主的只读视图，以及推进期间叠在视图之上的暂存格子。

use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 方块世界坐标，与地形域的 `BlockPos` 相同。
pub type Pos = [i32; 3];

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

    /// 区块里是否可能有满足 `wanted` 的方块：视图不提供种类时按“可能有”处理。
    pub(crate) fn chunk_may_have(&self, chunk: Pos, wanted: impl Fn(BlockId) -> bool) -> bool {
        self.view
            .chunk_blocks(chunk)
            .is_none_or(|blocks| blocks.into_iter().any(wanted))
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
