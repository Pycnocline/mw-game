//! 监控探头与监控屏的内容声明：方块与放置物品，随方块状态包装配，单机与服务端共用。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, StateKind, TextureLayout};

/// 探头方块：追加到方块表末尾的六向状态族（北、东、南、西、上、下），放下时按玩家朝向选变体，
/// 右键轮换朝向。前面是镜头。已有同名方块时跳过。
pub fn register_block(registry: &mut Registry) -> Result<(), String> {
    if registry.lookup(mw_mod_camera::CAMERA_BLOCK).is_some() {
        return Ok(());
    }
    let mut def = registry
        .texture_slots()
        .solid(mw_mod_camera::CAMERA_BLOCK, TextureLayout::Faced)?;
    def.usable = true;
    registry
        .register_stateful(def, StateKind::Facing6)
        .map(drop)?;
    register_screen(registry)
}

/// 监控屏方块：水平四向，放下时屏面朝着玩家。
fn register_screen(registry: &mut Registry) -> Result<(), String> {
    let mut def = registry
        .texture_slots()
        .solid(mw_mod_camera::SCREEN_BLOCK, TextureLayout::Faced)?;
    def.usable = true;
    registry
        .register_stateful(def, StateKind::Facing4)
        .map(drop)
}

/// 探头与监控屏的放置物品和暂定配方（待平衡）：探头是铁板夹电路板与玻璃镜头，屏换成玻璃板。
pub fn append_item(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [{"key": "camera_probe", "name": "监控探头", "category": "device",
        "max_stack": 16, "color": 7902848},
        {"key": "monitor_screen", "name": "监控屏", "category": "device",
        "max_stack": 64, "color": 2503224}]}"#;
    let recipes = r#"{"recipes": [{"id": "camera_probe", "station": "workbench",
        "shape": ["PGP", "PCP"], "key": {"P": "iron_plate", "G": "glass", "C": "circuit"},
        "output": {"item": "camera_probe", "count": 1}},
        {"id": "monitor_screen", "station": "workbench",
        "shape": ["PGP", "PCP"], "key": {"P": "iron_plate", "G": "glass", "C": "circuit"},
        "output": {"item": "monitor_screen", "count": 2}}]}"#;
    catalog.append(items, recipes)
}
