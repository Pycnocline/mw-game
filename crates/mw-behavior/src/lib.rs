//! 生物自己会做的事：闲逛、停下张望、绕开墙和悬崖走、受惊逃跑、跟着饲料走、脚下空了往下掉。只算决定，不碰世界、存档和图形。
//!
//! # 约定
//!
//! - 只用整数。结果只由种子、生物编号、游戏时刻、当前位姿和地形决定，单机、联机和回放一致。
//! - 不另存状态：要做什么由时刻推出，走到哪、面朝哪就是台账里的位姿。
//! - 长度单位毫米，时间单位毫秒，朝向单位毫度（0 朝 +Z，90000 朝 +X）。
//! - 地形由宿主给一个按格查询的闭包，查不到（区块没载入）按走不通处理。
//!   围栏这类不许踩上去的方块按 `solid` 加 `liquid` 报。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod animal;
mod fall;
mod heading;
mod steer;
mod wander;

pub use animal::{graze, sense, Scare, Senses};
pub use fall::{fall, GRAVITY_MM_S2, TERMINAL_FALL_MM_S};
pub use heading::{heading_of, Heading};
pub use steer::{standable_feet, steer, Cell, Cells, Stride};
pub use wander::{wander, Wanderer};
