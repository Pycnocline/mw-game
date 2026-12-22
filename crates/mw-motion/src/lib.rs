//! 会动的空间：给定游戏时间，直接算出它在哪、转到哪、有多快。
//!
//! 巨构的转动部分存成一套自己静止的方块格子，方块、碰撞和存档都在格子里算，转动时一格都不改。
//! 本包只回答这套格子此刻的姿态，不认识方块、玩家、存档和图形，尚未接入游戏。
//!
//! # 约定
//!
//! - 姿态只由 [`Time`] 和 [`Drive`] 决定，不逐帧累加，所以与帧率、更新次数无关。
//! - 存档和联机只需传 [`DriveState`] 这几个数，两边各自算出同样的角度。
//! - 长度单位是格，速度是格每秒，角速度是弧度每秒；[`Drive`] 里的转动按圈计。
//! - 一个空间可以挂在另一个空间上跟着走，见 [`Rig`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod drive;
mod pose;
mod quat;
mod rig;
mod time;

pub use drive::{Drive, DriveError, DriveState};
pub use pose::Pose;
pub use quat::Quat;
pub use rig::{Act, Rig, RigError, Seat, SpaceId};
pub use time::Time;
