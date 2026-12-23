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
mod farm_plants;
#[cfg(feature = "farm")]
mod farm_save;
#[cfg(feature = "farm")]
mod farm_site;

#[cfg(feature = "husbandry")]
pub mod husbandry;
#[cfg(feature = "husbandry")]
pub(crate) mod husbandry_data;
#[cfg(feature = "husbandry")]
mod husbandry_graze;
#[cfg(feature = "husbandry")]
mod husbandry_host;
#[cfg(feature = "husbandry")]
mod husbandry_tend;

#[cfg(feature = "combat")]
pub mod combat;
#[cfg(feature = "combat")]
mod combat_data;
#[cfg(feature = "combat")]
mod combat_despawn;
#[cfg(feature = "combat")]
mod combat_hit;
#[cfg(feature = "combat")]
mod combat_look;
#[cfg(feature = "combat")]
mod combat_ops;
#[cfg(feature = "combat")]
mod combat_sites;
#[cfg(feature = "combat")]
pub mod economy;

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
    ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FLEECE_ITEM, FODDER_ITEM,
    HUSBANDRY_DOMAIN, HUSBANDRY_PACK_ID, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};

#[cfg(feature = "combat")]
pub use combat::{combat_pack, CombatPack};
#[cfg(feature = "combat")]
pub use combat_data::{
    BONE_ITEM, COMBAT_PACK_ID, COMBAT_STATE_DOMAIN, IRON_SWORD, MOB_WANDERER_KIND, WOODEN_SWORD,
};
#[cfg(feature = "combat")]
pub use economy::{economy_pack, EconomyPack, ECONOMY_PACK_ID};

/// 单机适配层构造函数：包标识、单机玩法包标识与构造。工厂线的包还没有单机玩法包实例（块 G）。
type Adapter = (&'static str, fn() -> Box<dyn crate::pack::GameplayPack>);

/// 注册表里某个包对应的单机适配，未编译或没有适配时为 `None`。
fn adapter(id: &str) -> Option<Adapter> {
    match id {
        #[cfg(feature = "farm")]
        "farm" => Some((FARM_PACK_ID, farm_pack)),
        #[cfg(feature = "husbandry")]
        "husbandry" => Some((HUSBANDRY_PACK_ID, husbandry_pack)),
        #[cfg(feature = "combat")]
        "combat" => Some((COMBAT_PACK_ID, combat_pack)),
        #[cfg(feature = "combat")]
        "economy" => Some((ECONOMY_PACK_ID, economy_pack)),
        _ => None,
    }
}

/// 按启用的包标识追加单机玩法包实例（跳过已存在的同标识包）。
/// 顺序取注册表顺序，决定物品与生物登记顺序，与存档沿用的追加顺序一致。
pub(crate) fn append_builtin_packs(
    packs: &mut Vec<Box<dyn crate::pack::GameplayPack>>,
    enabled: &[&str],
) {
    for entry in mw_packs::builtin().entries() {
        let id = entry.manifest.id;
        if !enabled.contains(&id) {
            continue;
        }
        if let Some((pack_id, build)) = adapter(id) {
            if !packs.iter().any(|p| p.id() == pack_id) {
                packs.push(build());
            }
        }
    }
}
