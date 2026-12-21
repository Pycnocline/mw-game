//! 热锭物品与冷却器配方（暂定，待设计）。
//!
//! 分片 `industry-structures-1` 的冷却器配方只写“每块热锭输入冷却液 30 毫升、耗时 5000 毫秒，
//! 副产暖水”，没有写热锭是什么、冷却后得到什么。这里新增两种自有命名的热锭物品，各对应已有的
//! 一种锭；冷却器每块热锭出一块冷却后的锭。热锭目前没有产出途径，待设计。
//! 冷却器配方同时有物品与流体，物品配方和流体配方两条通路都装不下，所以由本模块直接拼成机器配方。

use serde_json::{json, Value};

use super::groups::INDUSTRY_GROUPS;
use crate::shard::load_shard;

/// 热锭：`(热锭物品键, 显示名, 冷却后的物品键)`。暂定，目前只有已有的两种锭。
pub const HOT_INGOTS: &[(&str, &str, &str)] = &[
    ("hot_iron_ingot", "热铁锭", "iron_ingot"),
    ("hot_copper_ingot", "热铜锭", "copper_ingot"),
];

/// 冶炼炉收的矿石与对应的热锭物品键：`(矿石键, 热锭键)`。暂定，其余矿种暂无映射，炉子不收。
pub const SMELT_ORES: &[(&str, &str)] = &[
    ("iron_ore", "hot_iron_ingot"),
    ("copper_ore", "hot_copper_ingot"),
];

/// 冶炼每批副产的炉渣物品键。物品本身由分片 `industry-ore` 声明（“炉渣”），这里只记下炉子放哪种。
pub const SMELT_SLAG: &str = "slag";

/// 冶炼每批副产的烟尘物品键，放进排放口。物品由分片 `industry-structures-2` 声明（“烟尘”）。
pub const SMELT_SOOT: &str = "soot";

/// 耗材口收的耐火砖物品键，由分片 `industry-structures-2` 声明（“炉衬耐火砖”）。
pub const SMELT_BRICK: &str = "refractory_brick";

/// 炉衬格收的炉衬物品键，下标加一即炉衬档位（最高炉温 2000、3000、4500 度）。物品由分片
/// `industry-structures-2` 声明；炉衬在目录里只是物品不是方块，所以“炉衬格”是耗材口里的一格。
pub const LINERS: [&str; 3] = ["liner_t1", "liner_t2", "liner_t3"];

/// 冷却器每块热锭的耗时与冷却液量，读自分片的冷却器条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoolerTiming {
    /// 每块热锭耗时，毫秒。
    pub ms: u64,
    /// 每块热锭耗冷却液，毫升。
    pub coolant_ml: u32,
}

/// 读分片 `base:cooler_t2` 的 `ms_per_ingot` 与 `coolant_ml_per_ingot`；缺字段返回 `None`。
pub fn cooler_timing() -> Option<CoolerTiming> {
    let group = INDUSTRY_GROUPS
        .iter()
        .find(|g| g.name == "industry-structures-1")?;
    let shard = load_shard(group.json).ok()?;
    let e = shard.entries.iter().find(|e| e.id == "base:cooler_t2")?;
    Some(CoolerTiming {
        ms: e.fields.get("ms_per_ingot")?.as_u64()?,
        coolant_ml: u32::try_from(e.fields.get("coolant_ml_per_ingot")?.as_u64()?).ok()?,
    })
}

/// 追加到物品表的热锭物品行。
pub fn hot_item_rows() -> Vec<Value> {
    HOT_INGOTS
        .iter()
        .map(|(key, name, _)| {
            json!({"key": key, "name": name, "category": "material",
                   "max_stack": super::DEFAULT_STACK, "color": 0xC8_5A_28})
        })
        .collect()
}
