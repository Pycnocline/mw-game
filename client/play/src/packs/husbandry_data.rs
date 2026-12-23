//! 畜牧玩法包的常量与物品/配方声明来自 `mw-mod-husbandry` 的共享宿主，
//! 这里只保留单机独有的生物登记形式与显示名。

use crate::pack::ActorTypeReg;
pub(crate) use mw_mod_husbandry::host::LEGACY_PENS_DOMAIN;
pub use mw_mod_husbandry::host::{
    ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND, EGG_ITEM, FLEECE_ITEM, FODDER_ITEM,
    HUSBANDRY_DOMAIN, HUSBANDRY_PACK_ID, MILK_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};

/// 乳牛、家禽与绒羊的贴图方块：物种在世界里按此方块的纹理渲染。
const TILE_BLOCKS: [&str; 3] = ["base:clay", "base:sand", "base:snow"];

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    crate::packs::registered::content(mw_mod_husbandry::MANIFEST.id)
        .actor_kinds()
        .into_iter()
        .zip(TILE_BLOCKS)
        .map(|(k, tile_block)| ActorTypeReg {
            kind: k.kind,
            spec: k.spec,
            tile_block,
        })
        .collect()
}

pub(crate) fn display_name(kind: &str) -> Option<String> {
    let key = match kind {
        ANIMAL_DAIRY_KIND => "play.husbandry.dairy",
        ANIMAL_FOWL_KIND => "play.husbandry.fowl",
        ANIMAL_FLEECE_KIND => "play.husbandry.fleece",
        _ => return None,
    };
    Some(crate::i18n::tr(key))
}
