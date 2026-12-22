//! 指挥台的内容声明：方块与放置物品，随方块状态包装配。用法见 `mw-command`。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 指挥台方块，右键使用。已有同名方块时跳过。
pub fn register_block(registry: &mut Registry) -> Result<(), String> {
    if registry.lookup(mw_command::POST_BLOCK).is_some() {
        return Ok(());
    }
    let mut def = registry
        .texture_slots()
        .solid(mw_command::POST_BLOCK, TextureLayout::Capped)?;
    def.usable = true;
    registry.register(def).map(drop)
}

/// 指挥台的放置物品与暂定配方（待平衡）：铁板、玻璃屏幕与电路板。
pub fn append_item(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [{"key": "command_post", "name": "指挥台", "category": "device",
        "max_stack": 16, "color": 3170224}]}"#;
    let recipes = r#"{"recipes": [{"id": "command_post", "station": "workbench",
        "shape": ["GGG", "PCP", "P P"], "key": {"P": "iron_plate", "G": "glass", "C": "circuit"},
        "output": {"item": "command_post", "count": 1}}]}"#;
    catalog.append(items, recipes)
}
