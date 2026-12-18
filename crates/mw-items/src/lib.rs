//! 物品、背包与合成的数据模型。不依赖窗口、图形或运行框架。

pub mod expand;
pub mod grid;
pub mod inventory;
pub mod item;
pub mod lookup;
pub mod player;
pub mod recipe;
pub mod recipe_data;
pub mod save;
pub mod sort;
pub mod transfer;

pub use expand::Expand;
pub use grid::Grid;
pub use inventory::Inventory;
pub use item::{Category, DataError, ItemDef, ItemId, ItemRegistry, ItemStack};
pub use player::PlayerInv;
pub use recipe::{Kind, Recipe, RecipeRegistry};
pub use transfer::Cursor;

/// 随包提供的物品与配方数据。
pub const ITEMS_JSON: &str = include_str!("../data/items.json");
pub const RECIPES_JSON: &str = include_str!("../data/recipes.json");

/// 读取随包数据，得到可直接使用的注册表。
pub fn builtin() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let items = ItemRegistry::from_json(ITEMS_JSON)?;
    let recipes = RecipeRegistry::from_json(&items, RECIPES_JSON)?;
    Ok((items, recipes))
}
