//! 一次分片装配的结果统计。

use std::collections::BTreeMap;

use super::shell_recipes::ShellRecipeCount;

/// 一次分片装配的结果统计。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShardReport {
    /// 追加的物品数。
    pub items_added: usize,
    /// 追加的分片配方数（不含机器壳放置物品的配方，见 `shell_recipes`）。
    pub recipes_added: usize,
    /// 因 `kind = "material"` 而未转成物品的条目数。
    pub materials_skipped: usize,
    /// 机器壳方块对应追加的放置物品数。
    pub shell_items_added: usize,
    /// 冶炼线（洗选、分离、直接熔炼）的暂定机器配方数，见 `ore_recipes`。
    pub ore_recipes: usize,
    /// 合金炉的暂定合金配方数，见 `alloy_recipes`。
    pub alloy_recipes: usize,
    /// 组件配方数（装配机与组件线各半），见 `component_recipes`。
    pub component_recipes: usize,
    /// 首件菌种样本的手工配方数。
    pub culture_recipes: usize,
    /// 回收机的暂定拆解配方数，见 `recycle_recipes`。
    pub recycle_recipes: usize,
    /// 混合机与离心机的暂定配方数，见 `mix_recipes`。
    pub mix_recipes: usize,
    /// 混合粉物品数，见 `mix_item_rows`。
    pub mix_items_added: usize,
    /// 蜂巢离心机（一档）的暂定配方数，见 `comb_recipes`。
    pub comb_recipes: usize,
    /// 农业物品机器（锯木台、晾晒架、纺车、织机）的暂定配方数，见 `farm_recipes`。
    pub farm_recipes: usize,
    /// 充电垫的暂定配方数（空电池充成满电池），见 `charge_recipes`。
    pub charge_recipes: usize,
    /// 手持工具的暂定配方数，见 `tool_recipes`。
    pub tool_recipes: usize,
    /// 机器壳放置物品的暂定配方：工作台升级配方与装配机配方各多少条。
    pub shell_recipes: ShellRecipeCount,
    /// 洁净车间的暂定配方数（切片与制芯片，见 `cleanroom_recipes`）。
    pub cleanroom_recipes: usize,
    /// 物流方块（高档箱罐、各式物品管）对应追加的放置物品数。
    pub logistics_items_added: usize,
    /// 与旧物品表重复、改登记为别名而未追加的物品数。
    pub aliased: usize,
    /// 冷却器配套的热锭物品数，见 `cooler`。
    pub hot_items_added: usize,
    /// 因 `kind = "block"` 而未转成物品的条目数（含已转成放置物品的机器壳）。
    pub blocks_skipped: usize,
    /// 被跳过的配方，按原因归类计数。
    pub recipes_skipped: BTreeMap<&'static str, usize>,
}
