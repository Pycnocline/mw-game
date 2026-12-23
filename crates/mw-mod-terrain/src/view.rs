//! 宿主实现的只读视图与写入口。

use crate::BreakSpec;
use mw_world::state::Aabb;
use mw_world::{coord, BlockId, Body, Coord, AIR, CHUNK_SIZE};

/// 方块世界坐标。
pub type BlockPos = [Coord; 3];

/// 方块所在区块的坐标。
pub fn chunk_of(pos: BlockPos) -> [Coord; 3] {
    pos.map(|c| c.div_euclid(coord(CHUNK_SIZE)))
}

/// 地形只读视图，服务端取自快照，单机取自借用的世界。
pub trait TerrainRead {
    /// 方块编号；区块未加载返回 `None`。
    fn block(&self, pos: BlockPos) -> Option<BlockId>;
    /// 区块修订；区块未加载返回 `None`。每次 [`crate::commit`] 触及该区块即加一。
    fn chunk_rev(&self, chunk: [Coord; 3]) -> Option<u64>;
    /// 方块的破坏规格；未登记的编号返回 `None`。
    fn break_spec(&self, block: BlockId) -> Option<BreakSpec>;
    /// 该格是否实心（参与碰撞与视线）。未加载按非实心处理。
    fn solid(&self, pos: BlockPos) -> bool;
    /// 该格能否被准星点选（用于视线核对目标格）。默认与 [`Self::solid`] 相同；
    /// 服务端对草丛、花、火把、含水植物等非实心可见方块返回 `true`。
    fn selectable(&self, pos: BlockPos) -> bool {
        self.solid(pos)
    }
    /// 该格能不能托住放在它上面的东西。看的是真实方块；瞄准窗口里的 [`Self::solid`] 只认视线。
    fn holds(&self, pos: BlockPos) -> bool {
        self.solid(pos)
    }
    /// 该格挡视线的盒子，单位 1/32 格。默认实心即整格；线缆、门、半砖只给有形状的部分。
    fn sight_boxes(&self, pos: BlockPos) -> Vec<Aabb> {
        if self.solid(pos) {
            vec![Aabb::FULL]
        } else {
            Vec::new()
        }
    }
    /// 该格的方块能否被放置的方块直接替换：非空气、非实心、非流体的植物之类。
    /// 实心判定（`solid`）对它们仍可能为真（准星能选中），默认一律不可替换。
    fn replaceable(&self, _pos: BlockPos) -> bool {
        false
    }
    /// 该格是否是流体方块（非实心但可被放置直接覆盖，含水植物要求原格是它）。默认返回 `false`。
    fn liquid(&self, _pos: BlockPos) -> bool {
        false
    }
    /// 含水方块所在的流体方块：放置要求原格是它，移除后原格变回它。默认都不含水。
    fn submerged_in(&self, _block: BlockId) -> Option<BlockId> {
        None
    }
    /// 方块在占好几格的整机里的角色，见 [`mw_world::body`]。默认都是单格方块。
    fn body(&self, _block: BlockId) -> Option<Body> {
        None
    }
    /// 整机能不能占用这一格：空气，或会被直接替换的草丛之类。看的是真实方块，与瞄准无关。
    fn vacant(&self, pos: BlockPos) -> bool {
        self.block(pos) == Some(AIR) || self.replaceable(pos)
    }
    /// 按稳定名称解析方块编号，未登记返回 `None`。
    fn block_id(&self, name: &str) -> Option<BlockId>;
    /// 手持方块 `block` 按命中面编号和放置环境编码（`mw_world::Placement::to_code`）选出的
    /// 状态族变体。编码或面编号不合法返回 `None`。默认不分变体，原样返回。
    fn placed_variant(&self, block: BlockId, _face: u8, _look: u8) -> Option<BlockId> {
        Some(block)
    }
    /// 手持大件 `held` 点在 `clicked` 上时改接到哪一格、放哪个方块：同一条生产线上的整机
    /// 会首尾贴齐。默认都放在被点的那一面外侧。
    fn joined(&self, _clicked: BlockPos, _held: BlockId) -> Option<(BlockPos, BlockId)> {
        None
    }
    /// 半砖叠成整格：`pos` 处是半砖、`face` 是它朝空着那半边的面、`block` 是同种半砖时，
    /// 返回叠成后的方块。
    fn stacked(&self, _pos: BlockPos, _face: u8, _block: BlockId) -> Option<BlockId> {
        None
    }
}

/// 宿主的区块存储。只在 [`crate::commit`] 里被调用。
pub trait TerrainWrite {
    /// 把一格改成给定方块。区块已由 `check` 保证加载，宿主不得失败。
    fn set(&mut self, pos: BlockPos, block: BlockId);

    /// 改写同一区块里的许多格，结果须与逐格 [`Self::set`] 相同。
    /// 成片改动走这里，宿主可以换成更快的整块写法。
    fn set_many(&mut self, chunk: [Coord; 3], sets: &[(BlockPos, BlockId)]) {
        let _ = chunk;
        sets.iter().for_each(|&(pos, block)| self.set(pos, block));
    }
}
