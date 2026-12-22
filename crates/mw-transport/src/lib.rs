//! 载具的运动规则：只做几何与积分，不认识物品、实体台账、联机或渲染。
//!
//! 世界经 [`mw_player::VoxelView`] 只读访问。未加载区块按实心处理（见该 trait 的约定），
//! 所以高速载具到达加载边界时停住，不会掉出世界。宿主保存载具状态、决定谁在驾驶，
//! 并把结果写到自己的实体和玩家身上。
//!
//! 朝向沿用玩家视角的约定：`yaw = 0` 朝 -z，前进方向 `(sin yaw, 0, -cos yaw)`。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod boat;

pub use boat::{Boat, BoatDrive, BoatParams};
