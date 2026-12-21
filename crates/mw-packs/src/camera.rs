//! 监控探头的内容声明：方块与放置物品，随方块状态包装配，单机与服务端共用。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 探头方块：追加到方块表末尾，薄壳外形由资源包的 `parts` 给出，所以不遮挡邻格。已有同名方块时跳过。
pub fn register_block(registry: &mut Registry) -> Result<(), String> {
    if registry.lookup(mw_mod_camera::CAMERA_BLOCK).is_some() {
        return Ok(());
    }
    let mut def = registry
        .texture_slots()
        .solid(mw_mod_camera::CAMERA_BLOCK, TextureLayout::Cube)?;
    def.opaque = false;
    registry.register(def).map(drop)
}

/// 探头的放置物品与暂定配方（待平衡）：两块铁板夹电路板与玻璃镜头。
pub fn append_item(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [{"key": "camera_probe", "name": "监控探头", "category": "device",
        "max_stack": 16, "color": 7902848}]}"#;
    let recipes = r#"{"recipes": [{"id": "camera_probe", "station": "workbench",
        "shape": ["PGP", "PCP"], "key": {"P": "iron_plate", "G": "glass", "C": "circuit"},
        "output": {"item": "camera_probe", "count": 1}}]}"#;
    catalog.append(items, recipes)
}
