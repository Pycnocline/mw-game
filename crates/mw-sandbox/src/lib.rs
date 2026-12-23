//! 基础沙盒的内容。宿主显式选择本包后才装入随身制作、建造和日常用具。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bed;
pub mod blocks;
pub mod bucket;
pub mod campfire;
pub mod casting_bed;
pub mod charge;
pub mod construction;
pub mod crafter;
pub mod doors;
pub mod enchant;
pub mod fishing;
mod glass;
pub mod hopper;
mod ice;
pub mod mapping;
pub mod opening;
pub mod rail;
mod signal_names;
mod themes;
pub mod wand;

pub use themes::THEMES;

use mw_items::{Catalog, DataError, ItemRegistry, RecipeRegistry};

/// 追加基础沙盒的物品和配方。组合多个包时，全部追加完再分配编号。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    for (_, data) in THEMES {
        catalog.append(data, data)?;
    }
    Ok(())
}

/// 只装入基础沙盒，不读取其他玩法包的声明。
pub fn builtin() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let mut catalog = Catalog::default();
    append_items(&mut catalog)?;
    catalog.build()
}
