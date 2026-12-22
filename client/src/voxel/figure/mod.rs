//! 玩家形象：分节的盒子人，单机第三人称和联机的其他玩家共用。
//!
//! 这里只有纯数据和纯函数。输入是一个人此刻站在哪、朝哪、在做什么（[`Person`]），
//! [`Walkers`] 按实际挪动算出姿势，[`figure_meshes`] 拼成普通的区块网格，
//! 走掉落物和生物同一条动态路径，所以受光、投影和倒影都与地形一致。

mod gait;
mod mesh;
mod style;

pub use gait::{Pose, Walkers};
pub use mesh::{figure_meshes, FigureDraw};
pub(in crate::voxel) use mesh::{push_box, Skin};
pub use style::{Style, TILE_NAMES};

use crate::voxel::drops::DropShape;
use glam::{Quat, Vec3};

/// 一个人这一帧的状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    /// 动作状态按它记，世界内稳定。
    pub id: u64,
    /// 脚底中心，世界坐标。
    pub feet: Vec3,
    /// 在脚下地面上走多快，格每秒；`None` 时按脚挪了多远算。环和车带着人走时不能按挪动算。
    pub pace: Option<f32>,
    /// 脚下的地面怎么歪：站在会转的结构上时头朝哪，平地是不转。
    pub turn: Quat,
    /// 水平角，弧度；0 面向 -Z。
    pub yaw: f32,
    /// 俯仰角，弧度；正值抬头。
    pub pitch: f32,
    /// 脚踩着东西。联机的其他玩家没有这项，传 `None` 由竖直移动推断。
    pub grounded: Option<bool>,
    pub swimming: bool,
    pub flying: bool,
    pub crouching: bool,
    /// 坐着：开车、划船、骑乘。
    pub seated: bool,
    /// 正在挖或打。
    pub acting: bool,
    /// 右手里拿的东西。
    pub held: Option<DropShape>,
}

impl Person {
    /// 站在平地上什么都没做的人。
    pub fn standing(id: u64, feet: Vec3, yaw: f32) -> Self {
        Self {
            id,
            feet,
            turn: Quat::IDENTITY,
            yaw,
            pitch: 0.,
            pace: None,
            grounded: None,
            swimming: false,
            flying: false,
            crouching: false,
            seated: false,
            acting: false,
            held: None,
        }
    }
}
