//! 农耕玩法包的宿主无关部分：常量与作物表、气候与灌溉采样、存档编码和交互规则。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都经此驱动 [`crate::FarmSystem`]，
//! 两边只负责把结果写回各自的世界：方块、掉落与背包。

mod book;
mod data;
mod kind;
mod rules;
mod sapling;
mod save;
mod site;
#[cfg(test)]
mod tests;
mod water;

pub use book::WaterBook;
pub use data::*;
pub use kind::{use_kind, UseKind};
pub use mw_crops::PlotState;
pub use rules::{empty_farm, CropDrops, Env, FarmHost, Stepped};
pub use sapling::{grow_edits, sapling_blocks, sapling_for_item, Saplings, SAPLING_GROW_MS};
pub use save::{decode, encode, WaterCache};
pub use site::{block_of, pos_of, rain_window, SharedSite};
pub use water::{
    sample_water, source_changed, valid_water, water_changes, Grid, Water, WaterChanges, DRY,
    WATER_RADIUS,
};
