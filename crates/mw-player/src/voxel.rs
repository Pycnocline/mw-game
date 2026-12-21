//! 玩家看到的世界。适配器把真实世界接到这里，未加载区块应报告 `Solid`，
//! 避免玩家掉出尚未加载的地面。

use crate::collide::Aabb;
use glam::IVec3;
use mw_world::HarvestReq;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    Air,
    Solid,
    Liquid,
}

pub trait VoxelView {
    fn medium(&self, cell: IVec3) -> Medium;

    /// 不是实心、却能被准星选中和徒手挖掉的格子（花草、灌木、火把）。射线穿不过它们。
    fn selectable(&self, _cell: IVec3) -> bool {
        false
    }

    /// 点选用的盒子，格内坐标 0..=1。`None` 表示整格。只影响准星射线，不影响移动碰撞。
    fn selection_boxes(&self, _cell: IVec3) -> Option<Vec<Aabb>> {
        None
    }

    /// 实心格的碰撞高度，范围 (0, 1]。半砖等低矮方块返回小于 1 的值。
    fn solid_height(&self, _cell: IVec3) -> f32 {
        1.0
    }

    /// 用当前工具挖开所需秒数。`None` 表示不可破坏，`Some(0.0)` 为瞬间破坏。
    fn break_seconds(&self, _cell: IVec3) -> Option<f32> {
        Some(1.0)
    }

    /// 采集该格所需的工具类别与最低等级，默认无需工具。
    fn harvest_req(&self, _cell: IVec3) -> Option<HarvestReq> {
        None
    }

    /// 非潜行右键是否会使用该方块（开面板、转动等）而不是贴面放置。
    fn usable(&self, _cell: IVec3) -> bool {
        false
    }

    /// 能否在此格放置方块。
    fn replaceable(&self, cell: IVec3) -> bool {
        self.in_bounds(cell) && self.medium(cell) != Medium::Solid
    }

    fn in_bounds(&self, _cell: IVec3) -> bool {
        true
    }
}
