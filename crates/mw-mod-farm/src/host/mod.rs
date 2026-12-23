//! 农耕玩法包的宿主无关部分：常量与作物表、气候与灌溉采样、光照采样、存档编码和交互规则。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都经此驱动 [`crate::FarmSystem`]，
//! 两边只负责把结果写回各自的世界：方块、掉落与背包。

mod book;
mod crops;
mod data;
mod kind;
mod light;
mod rules;
mod rules_actions;
mod rules_plants;
mod sapling;
mod save;
#[cfg(test)]
mod sim_tests;
mod site;
mod sticks;
#[cfg(test)]
mod tests;
mod water;
mod wild_growth;
mod wild_plant;

pub use book::WaterBook;
pub use crops::{
    crop_blocks, crop_of_block, crop_of_id, crop_of_seed, visual_stage, FieldCrop, FIELD_CROPS,
};
pub use data::*;
pub use kind::{use_kind, UseKind};
pub use light::{
    has_adjacent_water, has_growth_light, has_water_within, LIGHT_LOCAL_RADIUS, LIGHT_MIN_GROWTH,
    LIGHT_SKY_RANGE,
};
pub use mw_crops::plant::{CompostResult, PlantBlock};
pub use mw_crops::PlotState;
pub use rules::{empty_farm, CropDrops, Env, FarmHost, Stepped};
pub use sapling::{
    grow_edits, grow_edits_varied, is_sapling_block, sapling_blocks, sapling_for_item,
    SaplingState, Saplings, SAPLING_GROW_MS, SAPLING_RETRY_MS, SAPLING_STAGES,
    SAPLING_STAGE_BASE_MS,
};
pub use save::{decode, encode, WaterCache};
pub use site::{block_of, pos_of, rain_window, SharedSite};
pub use sticks::{seed_data, seed_traits, TRAITS_KEY};
pub use water::{
    sample_water, source_changed, valid_water, water_changes, Grid, Water, WaterChanges, DRY,
    WATER_RADIUS,
};
pub use wild_growth::{growth_edit, WildGrowthStep};
pub use wild_plant::{WildPlantKind, WildPlantState, WildPlants, WILD_RETRY_MS};
