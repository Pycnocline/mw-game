//! 玩法包相关的对外名称，由包根统一转出，外部仍按 `mw_play::名称` 使用。

pub use crate::pack::{ActorTypeReg, GameplayPack, PackConfig, PACKS_ID};
pub use crate::pack_ctx::{InteractionOutcome, PackContext, PackEvent};
pub use crate::pack_factory::{PackCtorFn, PackFactory};
#[cfg(feature = "combat")]
pub use crate::pack_manifest::COMBAT_MANIFEST;
#[cfg(feature = "farm")]
pub use crate::pack_manifest::FARM_MANIFEST;
#[cfg(feature = "husbandry")]
pub use crate::pack_manifest::HUSBANDRY_MANIFEST;
pub use crate::pack_manifest::{
    pack_config_from_requirements, pack_config_from_saved, pack_manifests_for,
    read_saved_pack_config, resolve_pack_plan,
};
#[cfg(feature = "combat")]
pub use crate::packs::{
    combat_pack, economy_pack, CombatPack, EconomyPack, BONE_ITEM, COMBAT_PACK_ID,
    COMBAT_STATE_DOMAIN, ECONOMY_PACK_ID, IRON_SWORD, MOB_WANDERER_KIND, WOODEN_SWORD,
};
#[cfg(feature = "farm")]
pub use crate::packs::{
    farm_pack, FarmPack, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN,
    PRODUCE_WHEAT, SEED_WHEAT, WOODEN_HOE,
};
#[cfg(feature = "husbandry")]
pub use crate::packs::{
    husbandry_pack, HusbandryPack, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND,
    EGG_ITEM, FLEECE_ITEM, FODDER_ITEM, HUSBANDRY_DOMAIN, HUSBANDRY_PACK_ID, MILK_ITEM,
    PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
#[cfg(feature = "factory")]
pub use crate::tank_api::fluid_label;
#[cfg(feature = "factory")]
pub use crate::tanks::{Cell, Tanks, COLUMN_MAX};
