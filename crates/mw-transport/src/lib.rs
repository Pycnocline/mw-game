//! 载具（小船、矿车与坐骑）的运动规则与宿主共用的约定：只做几何与积分，不读写物品、实体台账、联机或渲染。
//!
//! 世界经 [`mw_player::VoxelView`] 只读访问。未加载区块按实心处理（见该 trait 的约定），
//! 所以高速载具到达加载边界时停住，不会掉出世界。宿主保存载具状态、决定谁在驾驶，
//! 并把结果写到自己的实体和玩家身上。
//!
//! 朝向沿用玩家视角的约定：`yaw = 0` 朝 -z，前进方向 `(sin yaw, 0, -cos yaw)`。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod boat;
mod cart;
mod mount;
mod shared;

/// 重力加速度（格/秒²），取底座统一物理的主世界基准，载具不另设数值。
pub const GRAVITY: f32 = mw_physics::DEFAULT_BASE_GRAVITY as f32;

pub use boat::{Boat, BoatDrive, BoatParams};
pub use cart::{Cart, CartDrive, CartParams, Heading, Rail, RailView, RAIL_TOP};
pub use mount::{Mount, MountDrive, MountParams};
pub use shared::{
    heading_from_motion, item_of, BOAT_HALF_WIDTH_MM, BOAT_HEIGHT_MM, BOAT_ITEM, BOAT_KIND,
    BOAT_SEAT_UP, CART_HALF_WIDTH_MM, CART_HEIGHT_MM, CART_ITEM, CART_KIND, CART_SEAT_UP,
    MOUNT_HALF_WIDTH_MM, MOUNT_HEIGHT_MM, MOUNT_HOST_KIND, MOUNT_KIND, MOUNT_SEAT_UP, SADDLE_ITEM,
};
