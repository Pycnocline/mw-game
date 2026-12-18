//! 物品、背包与合成的数据模型。不依赖窗口、图形或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod data;
pub mod expand;
pub mod food;
pub mod grid;
pub mod inventory;
pub mod item;
pub mod lookup;
pub mod payload;
pub mod player;
pub mod recipe;
pub mod recipe_data;
pub mod save;
pub mod sort;
pub mod transfer;
pub mod tree;

pub use data::{DataId, ItemData};
pub use expand::Expand;
pub use food::Food;
pub use grid::Grid;
pub use inventory::Inventory;
pub use item::{Category, DataError, ItemDef, ItemId, ItemRegistry, ItemStack};
pub use player::PlayerInv;
pub use recipe::{Kind, Recipe, RecipeRegistry};
pub use transfer::Cursor;

/// 随包提供的物品与配方数据。
pub const ITEMS_JSON: &str = include_str!("../data/items.json");
pub const RECIPES_JSON: &str = include_str!("../data/recipes.json");
/// 库网（数字存储网络）的物品与配方，与基础数据合并后一起加载。
pub const VAULT_ITEMS_JSON: &str = include_str!("../data/vault_items.json");
pub const VAULT_RECIPES_JSON: &str = include_str!("../data/vault_recipes.json");

/// 把若干份 `{"<field>": [...]}` 数据合成一份，条目按给出的顺序排列。
fn merge(field: &str, parts: &[&str]) -> Result<String, DataError> {
    let mut all = Vec::new();
    for part in parts {
        let mut value: serde_json::Value = serde_json::from_str(part)?;
        match value.get_mut(field).and_then(|v| v.as_array_mut()) {
            Some(list) => all.append(list),
            None => return Err(DataError(format!("数据缺少 {field} 列表"))),
        }
    }
    Ok(serde_json::json!({ field: all }).to_string())
}

/// 读取随包数据，得到可直接使用的注册表。
pub fn builtin() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let items = ItemRegistry::from_json(&merge("items", &[ITEMS_JSON, VAULT_ITEMS_JSON])?)?;
    let recipes = RecipeRegistry::from_json(
        &items,
        &merge("recipes", &[RECIPES_JSON, VAULT_RECIPES_JSON])?,
    )?;
    Ok((items, recipes))
}
