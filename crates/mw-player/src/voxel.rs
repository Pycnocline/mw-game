//! 玩家看到的世界。适配器把真实世界接到这里，未加载区块应报告 `Solid`，
//! 避免玩家掉出尚未加载的地面。

use crate::cell::CellVec;
use crate::collide::Aabb;
use glam::{DVec3, Vec2, Vec3};
use mw_physics::MaterialId;
use mw_world::HarvestReq;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medium {
    Air,
    Solid,
    Liquid,
    Lava,
}

impl Medium {
    /// 是否为可浮游的液体介质（水或熔岩）。
    pub fn is_liquid(self) -> bool {
        matches!(self, Self::Liquid | Self::Lava)
    }
}

/// 脚下是什么地面，决定起步和刹车的手感。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Plain,
    Ice,
    Sand,
    Mud,
    Snow,
}

impl Surface {
    /// 对应统一的稳定物理材质标识（`namespace:name`）。
    pub fn material_id(self) -> MaterialId {
        let id = match self {
            Self::Plain => "base:plain",
            Self::Ice => "base:ice",
            Self::Sand => "base:sand",
            Self::Mud => "base:mud",
            Self::Snow => "base:snow",
        };
        MaterialId(id.to_owned())
    }
}

/// 弯过的格子（例如大环的表皮）在真实空间里的样子。
///
/// 碰撞始终在直的格子里算，只有两处要折算：走多快，以及准星看到哪。
/// 本包不认识具体形状，由适配器提供。
pub trait Bend {
    /// 真实速度乘上它，得到格子坐标每秒的变化。竖直方向应为 1。
    fn pace(&self, at: DVec3) -> Vec3;

    /// 从格子里的 `from` 出发，沿真实空间的直线走 `distance` 格以后，落在格子里的哪里。
    ///
    /// `dir` 是单位向量，按 `from` 处格子三个轴的方向给出。绕过一圈时坐标要接着往外数，
    /// 不能跳回起点，否则射线会断开。
    fn sight(&self, from: DVec3, dir: Vec3, distance: f32) -> DVec3;
}

pub trait VoxelView {
    fn medium(&self, cell: CellVec) -> Medium;

    /// 踩在这一格上的手感。
    fn surface(&self, _cell: CellVec) -> Surface {
        Surface::Plain
    }

    /// 踩在这一格上的物理材质标识，默认由 [`Self::surface`] 映射。
    fn material(&self, cell: CellVec) -> MaterialId {
        self.surface(cell).material_id()
    }

    /// 这一格流水推人的速度（x、z 方向，格每秒）。静水为零。
    fn current(&self, _cell: CellVec) -> Vec2 {
        Vec2::ZERO
    }

    /// 液体格内的液面高度（0..=1），非液体或整格液体返回 `1.0`。
    fn fluid_height(&self, _cell: CellVec) -> f32 {
        1.0
    }

    /// 格子是弯的时返回形状。默认是直的，主世界不用管。
    fn bend(&self) -> Option<&dyn Bend> {
        None
    }

    /// 重力方向，单位向量，按格子三个轴给出。倾斜的载具由适配器改，默认正下方。
    fn down(&self) -> Vec3 {
        Vec3::NEG_Y
    }

    /// 不是实心、却能被准星选中和徒手挖掉的格子（花草、灌木、火把）。射线穿不过它们。
    fn selectable(&self, _cell: CellVec) -> bool {
        false
    }

    /// 点选用的盒子，格内坐标 0..=1。`None` 表示整格。只影响准星射线，不影响移动碰撞。
    fn selection_boxes(&self, _cell: CellVec) -> Option<Vec<Aabb>> {
        None
    }

    /// 实心格的碰撞高度，范围 (0, 1]。半砖等低矮方块返回小于 1 的值。
    fn solid_height(&self, _cell: CellVec) -> f32 {
        1.0
    }

    /// 实心格的实际碰撞盒，格内坐标（高度可超过 1）。`None` 按 [`Self::solid_height`] 的整格处理。
    fn collision_boxes(&self, _cell: CellVec) -> Option<Vec<Aabb>> {
        None
    }

    /// 身体在这一格里能否攀爬（梯子）。
    fn climbable(&self, _cell: CellVec) -> bool {
        false
    }

    /// 这一格里能爬的盒子，格内坐标（机器上的梯子）。贴着它们就能爬，不看整格。
    fn climb_boxes(&self, _cell: CellVec) -> Vec<Aabb> {
        Vec::new()
    }

    /// 用当前工具挖开所需秒数。`None` 表示不可破坏，`Some(0.0)` 为瞬间破坏。
    fn break_seconds(&self, _cell: CellVec) -> Option<f32> {
        Some(1.0)
    }

    /// 采集该格所需的工具类别与最低等级，默认无需工具。
    fn harvest_req(&self, _cell: CellVec) -> Option<HarvestReq> {
        None
    }

    /// 非潜行右键是否会使用该方块（开面板、转动等）而不是贴面放置。
    fn usable(&self, _cell: CellVec) -> bool {
        false
    }

    /// 能否在此格放置方块。
    fn replaceable(&self, cell: CellVec) -> bool {
        self.in_bounds(cell) && self.medium(cell) != Medium::Solid
    }

    fn in_bounds(&self, _cell: CellVec) -> bool {
        true
    }
}
