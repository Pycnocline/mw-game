//! 远行：生存里去外域采矿并运回家的规则。
//!
//! 只有纯数据与纯规则，不读时钟、不碰渲染与存档目录。宿主（`mw-play`）负责把它接到
//! 维度、方块交互和箱子上。通行、燃料和货运节拍的设计见 `docs/design/world/region-access.md`。
//!
//! - [`far`]：远外域的地形生成器。
//! - [`capsule`]：远行舱的搭法、目的地与燃料。
//! - [`freight`]：钻机产出与货运节拍。
//! - [`structures`]：钻机和货运发射台的搭法。
//! - [`station`]：每个维度记着的起降点。
//! - [`blocks`]：方块、物品和配方登记。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod blocks;
pub mod capsule;
pub mod far;
pub mod freight;
pub mod station;
pub mod structures;

pub use far::{far_world, nearest_tungsten, FAR_DIMENSION, FAR_PRESET};
