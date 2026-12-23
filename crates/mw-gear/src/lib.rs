//! 组装工具的无图形核心：材料、部件、性能公式、损坏与修复、浇铸记账。
//!
//! 设计见 `docs/design/tools/modular-tools.md`。本包不依赖任何其他项目模块：
//! 物品系统、界面和客户端通过本包的公开类型读写工具，存档只用 [`ToolState::to_bytes`]
//! 产生的字节（放进物品附加数据的 `gear.tool` 键）。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod cast;
pub mod magic_body_augment_slots;
pub mod magic_corruption_tier_gear;
pub mod magic_enchantment_overcharge;
pub mod magic_enchantment_overcharge_later;
pub mod magic_fiber_weaving_equipment;
pub mod magic_life_essence_gear;
pub mod magic_wand_industrial_assembly;
pub mod magic_wand_state;
pub mod material;
pub mod tool;
pub mod tools_accessory_slots;
pub mod tools_area_builder_later;
pub mod tools_blueprint_later;
pub mod tools_modular_armor_later;
pub mod tools_modular_tools_1;
pub mod tools_modular_tools_2;
pub mod tools_modular_tools_3;
pub mod tools_modular_tools_later;
pub mod tools_powered_suit_later;
pub mod tools_tool_material_traits_later;

pub use cast::{Pool, UNITS_PER_PART_UNIT};
pub use material::{Material, MaterialError, MaterialTable};
pub use tool::{break_time_ms, Part, Shape, Stats, ToolParts, ToolState};

/// 随包提供的材料表。
pub const MATERIALS_JSON: &str = include_str!("../data/materials.json");

/// 读取随包材料表。
pub fn builtin() -> Result<MaterialTable, MaterialError> {
    MaterialTable::from_json(MATERIALS_JSON)
}
