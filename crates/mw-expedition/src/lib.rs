//! 废城探险的规则库与第一张固定地图（#1879 第一块）。
//!
//! [`rules`] 是纯规则：工程单的缺口与交付、积水的排出、维修间的初始物资。
//! [`map`] 是固定地图的坐标与方块名，[`DistrictStage`] 把它铺进超平坦世界。
//! 本包不认识站点、宿主和界面；时间只接受调用方给的游戏毫秒。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod map;
pub mod rules;
mod stage;

pub use mw_worldgen::Stage;
pub use stage::{DistrictBlocks, DistrictStage, STAGE_BLOCKS};

/// 存档里钉选废城探险固定地图的生成预设名。
pub const EXPEDITION_PRESET: &str = "expedition";
