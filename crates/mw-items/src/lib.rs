//! 物品、背包与合成的数据模型。不依赖窗口、图形或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

mod catalog;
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
pub mod tool;
pub mod tools_animated_doors_later;
pub mod tools_backpacks;
pub mod tools_floor_markings_later;
pub mod tools_floodlights_later;
pub mod tools_guide_pages_later;
pub mod tools_display_furniture_later;
pub mod tools_catwalks_later;
pub mod tools_expedition_pack_later;
pub mod tools_block_variants_later_2;
pub mod tools_block_variants_later_1;
pub mod tools_inventory_sorting;
pub mod tools_inventory_sorting_later;
pub mod tools_map_waypoints;
pub mod tools_misc;
pub mod transfer;
pub mod tree;

pub use catalog::Catalog;
pub use data::{DataId, ItemData};
pub use expand::Expand;
pub use food::Food;
pub use grid::Grid;
pub use inventory::Inventory;
pub use item::{Category, DataError, ItemDef, ItemId, ItemRegistry, ItemStack};
pub use player::PlayerInv;
pub use recipe::{Kind, Recipe, RecipeRegistry};
pub use tool::{ToolKind, ToolSpec, TOOL_WEAR_KEY};
pub use transfer::Cursor;
