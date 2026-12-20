//! 可选内置玩法包模块：均通过特性开关装配，默认关闭时不参与编译。

#[cfg(any(feature = "farm", feature = "husbandry", feature = "combat"))]
mod registered;

#[cfg(feature = "farm")]
pub mod farm;
#[cfg(feature = "farm")]
mod farm_data;
#[cfg(feature = "farm")]
mod farm_ops;
#[cfg(feature = "farm")]
mod farm_save;
#[cfg(feature = "farm")]
mod farm_site;

#[cfg(feature = "husbandry")]
pub mod husbandry;
#[cfg(feature = "husbandry")]
mod husbandry_data;
#[cfg(feature = "husbandry")]
mod husbandry_host;

#[cfg(feature = "combat")]
pub mod combat;
#[cfg(feature = "combat")]
mod combat_data;
#[cfg(feature = "combat")]
mod combat_ops;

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
    ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FODDER_ITEM, HUSBANDRY_DOMAIN,
    HUSBANDRY_PACK_ID, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};

#[cfg(feature = "combat")]
pub use combat::{combat_pack, CombatPack};
#[cfg(feature = "combat")]
pub use combat_data::{
    BONE_ITEM, COMBAT_PACK_ID, COMBAT_STATE_DOMAIN, IRON_SWORD, MOB_WANDERER_KIND, WOODEN_SWORD,
};

/// 按开关追加编译期已启用的内置玩法包（跳过已存在的同标识包）。
#[cfg_attr(
    not(any(feature = "farm", feature = "husbandry", feature = "combat")),
    allow(unused_variables, clippy::ptr_arg)
)]
pub(crate) fn append_builtin_packs(
    packs: &mut Vec<Box<dyn crate::pack::GameplayPack>>,
    enable_farm: bool,
    enable_husbandry: bool,
    enable_combat: bool,
) {
    #[cfg(feature = "farm")]
    if enable_farm && !packs.iter().any(|p| p.id() == FARM_PACK_ID) {
        packs.push(farm_pack());
    }
    #[cfg(not(feature = "farm"))]
    let _ = enable_farm;
    #[cfg(feature = "husbandry")]
    if enable_husbandry && !packs.iter().any(|p| p.id() == HUSBANDRY_PACK_ID) {
        packs.push(husbandry_pack());
    }
    #[cfg(not(feature = "husbandry"))]
    let _ = enable_husbandry;
    #[cfg(feature = "combat")]
    if enable_combat && !packs.iter().any(|p| p.id() == COMBAT_PACK_ID) {
        packs.push(combat_pack());
    }
    #[cfg(not(feature = "combat"))]
    let _ = enable_combat;
}
