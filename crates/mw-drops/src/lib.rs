//! 世界里的掉落物：从方块、机器、死亡或玩家手里落到地上的物品堆。
//!
//! 本 crate 只管掉落物自己的规则：受 `mw-physics` 统一重力、参考系惯性加速度与库仑摩擦，
//! 被水流推并上浮、被同空间玩家吸附拾取、同空间且同附加数据合并、久了消失、能存进字节。
//! 它不认识世界和背包，只通过 [`Field`]（脚下实心、液体、水流与材质）和拾取回调交换数据。
//!
//! 位置单位是格，一格一米。

mod bytes;
mod drops;
mod env;
mod keyed;
mod loc;
mod merge;
mod physics;
mod ring_accel;

pub use bytes::DecodeError;
pub use drops::{Drops, ItemDrop, Params};
pub use env::{
    corotating_tangent_vel, enter_from_outer_vel, outside_vehicle_bounds, release_throw_vel_outer,
    release_to_outer_vel, DropEnv, DEFAULT_DROP_MATERIAL, DEFAULT_DROP_MATERIAL_ID,
    DEFAULT_SURFACE_MATERIAL, DEFAULT_SURFACE_MATERIAL_ID, VEHICLE_LEAVE_ABOVE,
};
pub use loc::{space_frame_id, DropLocation, DEFAULT_DIM, DEFAULT_FRAME};
pub use mw_physics::{FrameSample, MaterialDef, MaterialId, MaterialPairOverride};
pub use physics::{Field, RADIUS};
