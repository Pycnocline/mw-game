//! 电力分片的燃料发电机与变压器：二级燃烧发电机、焚烧炉与 `transformer_t1` 至 `t7` 接入同一套电网类型。
//! 能量口按线缆登记（上限为该级额定功率乘宽度）。普通线缆、光伏与储能柜由机器壳映射（`shell_machines.json`）负责，这里不重复。
//!
//! 数值取自 `docs/design/power/content.md` 的条目描述（额定输出、容量、热值乘效率）。分片方块或物品缺失的条目会被跳过，
//! 这样没有登记分片的世界（无头测试、旧存档）照常启动。

use crate::content::POWER_FLUID_RECIPE_BASE;
use crate::{Content, ContentError};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_world::BlockRegistry;
use serde_json::Value;

/// 电力分片暂定数值表。
pub const POWER_SHARD_JSON: &str = include_str!("../data/power_shard.json");

impl Content {
    /// 载入电力分片里已登记方块的燃料发电机，缺失的条目与燃料物品跳过。
    pub fn load_power_shard(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let mut doc: Value =
            serde_json::from_str(POWER_SHARD_JSON).map_err(|e| ContentError(e.to_string()))?;
        for section in [
            "generators",
            "fluid_generators",
            "transformers",
            "bus",
            "cables",
            "machines",
        ] {
            if let Some(Value::Array(list)) = doc.get_mut(section) {
                list.retain(|e| {
                    e.get("block")
                        .and_then(Value::as_str)
                        .is_some_and(|b| blocks.lookup(b).is_some())
                });
            }
        }
        for section in ["liquids", "diodes", "shafts", "gearboxes"] {
            if let Some(Value::Array(list)) = doc.get_mut(section) {
                list.retain(|e| e.as_str().is_some_and(|b| blocks.lookup(b).is_some()));
            }
        }
        if let Some(Value::Array(list)) = doc.get_mut("generators") {
            for g in list {
                if let Some(Value::Object(fuel)) =
                    g.get_mut("fuel").and_then(|f| f.get_mut("items"))
                {
                    fuel.retain(|k, _| items.id(k).is_some());
                }
            }
        }
        let d = serde_json::from_value(doc).map_err(|e| ContentError(e.to_string()))?;
        Self::from_def(d, items, recipes, blocks, POWER_FLUID_RECIPE_BASE)
    }
}
