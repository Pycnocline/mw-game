//! 通用机柜的内容声明：机柜方块、插槽部件物品和暂定配方。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, StateKind, TextureLayout};

/// 机柜方块名。
pub const CABINET_BLOCK: &str = "base:rack_cabinet";

/// 机柜方块：追加到方块表末尾的水平四向状态族，前面是柜门。已有同名方块时跳过。
pub fn register_block(registry: &mut Registry) -> Result<(), String> {
    if registry.lookup(CABINET_BLOCK).is_some() {
        return Ok(());
    }
    let mut def = registry
        .texture_slots()
        .solid(CABINET_BLOCK, TextureLayout::Faced)?;
    def.usable = true;
    registry
        .register_stateful(def, StateKind::Facing4)
        .map(drop)
}

/// 机柜与全部部件的物品和配方（配方待平衡）。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    catalog.append(
        include_str!("../data/rack_items.json"),
        include_str!("../data/rack_recipes.json"),
    )
}
