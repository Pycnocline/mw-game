//! First-tier content: which blocks are cables, machines, generators and storage,
//! with their numbers, read from `data/tier1.json`. Machine recipes come from the
//! shared recipe table (`Process` recipes), so one recipe is written once.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

use mw_items::{Catalog, DataError, ItemRegistry, RecipeRegistry};

pub mod catalog;
mod content;
mod content_bus;
mod content_cooler;
mod content_fluid_gen;
mod content_lines;
mod content_recipes;
mod content_shell;
pub mod copperworks_items;
mod data;
mod defaults;
mod endgame_catalyst_recipes;
pub mod endgame_forge_recipes;
pub mod endgame_recipes;
mod endgame_resolver_recipes;
mod endgame_scale;
pub mod logistics_blocks;
mod power_shard;
pub mod press_line_items;
pub mod rig_stage_items;
pub mod shard;
pub mod shard_alias;
pub mod shard_blocks;
pub mod shard_extra;
pub mod shard_items;
pub mod shard_names;
mod station_book;
pub mod steelworks_items;
pub mod survival;
mod whole_machine_items;

pub use content::{Content, ContentError, CHEM1_JSON, TIER1_JSON};
pub use content_cooler::chem_fluid_id;
pub use content_shell::{shell_window_blocks, SHELL_JSON};
pub use defaults::{DefaultRecipes, DEFAULT_RECIPES_JSON};
pub use power_shard::POWER_SHARD_JSON;
pub use shard::*;
pub use station_book::station_book;

/// 给基础沙盒追加遗迹与外域的可采集物。此包不声明加工配方。
pub fn append_region_items(catalog: &mut Catalog) -> Result<(), DataError> {
    catalog.append(
        include_str!("../data/region_items.json"),
        r#"{"recipes":[]}"#,
    )
}

/// 组装现有试玩世界的完整物品与配方表。桌面、工场与电网必须共用这份顺序。
/// 基础沙盒可单独调用 `mw_sandbox::builtin`。
pub fn default_items() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    default_items_with(r#"{"items": []}"#)
}

/// [`default_items`] 再加 `extra` 声明的物品。上层玩法包声明的物品这里不认识，
/// 不依赖玩法包的模块用它补上自己核对时要的那几件。
pub fn default_items_with(extra: &str) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    // 终局、魔法的分片物品接在工业分片之后，顺序与 mw-packs 注册表一致（终局在前）。
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::MAGIC_GROUPS)?;
    // 铜厂的中间料和成品由终局包声明，这里同样补上。
    copperworks_items::append_goods(&mut catalog)?;
    catalog.append(extra, r#"{"recipes": []}"#)?;
    catalog.build()
}

/// [`default_items_with`] 再加整台放下的厂房大型设备（压板线、钢铁厂、铜厂），核对厂房图纸用。
pub fn plant_items_with(extra: &str) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    press_line_items::append_press_line(&mut catalog)?;
    steelworks_items::append_steelworks(&mut catalog)?;
    copperworks_items::append_copperworks(&mut catalog)?;
    endgame_recipes::append_endgame_recipes(&mut catalog)?;
    catalog.append(extra, r#"{"recipes": []}"#)?;
    catalog.build()
}

/// [`default_items`] 再加终局包的机器配方与中间件，装配方式与终局玩法包一致。
pub fn endgame_items() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let known = catalog_base()?.build()?.0;
    let mut catalog = catalog_base()?;
    shard_items::append_shard_items(&mut catalog, &known, shard_items::INDUSTRY_GROUPS)?;
    shard_extra::append_extra_items(&mut catalog, &known, shard_items::ENDGAME_GROUPS)?;
    endgame_recipes::append_endgame_recipes(&mut catalog)?;
    catalog.build()
}

fn catalog_base() -> Result<Catalog, DataError> {
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog)?;
    append_region_items(&mut catalog)?;
    mw_machine::append_items(&mut catalog)?;
    mw_vault::append_items(&mut catalog)?;
    Ok(catalog)
}

impl Content {
    /// 将已装配的配方表交给排产器建立索引。移出后 recipes_for 返回空切片。
    pub fn take_recipes(
        &mut self,
    ) -> std::collections::BTreeMap<mw_world::BlockId, Vec<mw_machine::Recipe>> {
        std::mem::take(&mut self.recipes)
    }
}
