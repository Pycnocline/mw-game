//! 畜牧玩法包的常量与物品/配方声明来自 `mw-mod-husbandry` 的共享宿主，
//! 这里只保留单机独有的生物登记形式与显示名。

use crate::pack::ActorTypeReg;
use mw_mod_husbandry::host::actor_specs;

pub use mw_mod_husbandry::host::{
    ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FODDER_ITEM, HUSBANDRY_DOMAIN,
    HUSBANDRY_PACK_ID, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
pub(crate) use mw_mod_husbandry::host::{
    ITEMS_JSON as HUSBANDRY_ITEMS_JSON, LEGACY_PENS_DOMAIN, RECIPES_JSON as HUSBANDRY_RECIPES_JSON,
};

/// 乳牛与家禽的贴图方块：物种在世界里按此方块的纹理渲染。
const TILE_BLOCKS: [&str; 2] = ["base:clay", "base:sand"];

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    actor_specs()
        .into_iter()
        .zip(TILE_BLOCKS)
        .map(|((kind, spec), tile_block)| ActorTypeReg {
            kind,
            spec,
            tile_block,
        })
        .collect()
}

pub(crate) fn display_name(kind: &str) -> Option<String> {
    let key = match kind {
        ANIMAL_DAIRY_KIND => "play.husbandry.dairy",
        ANIMAL_FOWL_KIND => "play.husbandry.fowl",
        _ => return None,
    };
    Some(crate::i18n::tr(key))
}
