//! 可选内置玩法包模块：均通过特性开关装配，默认关闭时不参与编译。

#[cfg(feature = "farm")]
pub mod farm;
#[cfg(feature = "farm")]
mod farm_data;
#[cfg(feature = "farm")]
mod farm_ops;
#[cfg(feature = "farm")]
mod farm_save;

#[cfg(feature = "farm")]
pub use farm::{farm_pack, FarmPack};
#[cfg(feature = "farm")]
pub use farm_data::{
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN, PRODUCE_WHEAT, SEED_WHEAT,
    WOODEN_HOE,
};
