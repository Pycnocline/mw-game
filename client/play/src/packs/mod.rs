//! 可选内置玩法包模块：均通过特性开关装配，默认关闭时不参与编译。

#[cfg(feature = "farm")]
pub mod farm;
#[cfg(feature = "farm")]
mod farm_data;
#[cfg(feature = "farm")]
mod farm_ops;
#[cfg(feature = "farm")]
mod farm_save;

#[cfg(feature = "husbandry")]
pub mod husbandry;
#[cfg(feature = "husbandry")]
mod husbandry_data;
#[cfg(feature = "husbandry")]
mod husbandry_ops;
#[cfg(feature = "husbandry")]
mod husbandry_save;

#[cfg(feature = "farm")]
pub use farm::{farm_pack, FarmPack};
#[cfg(feature = "farm")]
pub use farm_data::{
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN, PRODUCE_WHEAT, SEED_WHEAT,
    WOODEN_HOE,
};

#[cfg(feature = "husbandry")]
pub use husbandry::{husbandry_pack, HusbandryPack};
#[cfg(feature = "husbandry")]
pub use husbandry_data::{
    ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FODDER_ITEM, HUSBANDRY_PACK_ID,
    HUSBANDRY_PENS_DOMAIN, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
