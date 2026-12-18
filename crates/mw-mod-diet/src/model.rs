//! 饮食与厨房系统的只读视图、事件与玩家状态结构。

use mw_diet::{Buffs, DietRules, Hunger, HungerStatus, Intensity, Nutrients, Variety, ZeroEffect};
use std::collections::BTreeMap;

/// 玩家完成一次进食后向同刻后续阶段发出的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MealEaten {
    /// 进食的玩家编号。
    pub player: u32,
    /// 所食菜品标识。
    pub dish_key: String,
    /// 按难度校准后的实际饱食度增量。
    pub effective_satiety: u32,
    /// 进食后菜品多样性所处档位（`0..=3`）。
    pub variety_tier: u8,
}

/// 玩家使用厨房设施完成一次烹调扣料后发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DishCooked {
    /// 烹调的玩家编号。
    pub player: u32,
    /// 本次消耗的水量，单位微升（千分之一毫升整数单位）。
    pub water_micro: u32,
    /// 本次从橱柜与随身背包合计消耗的食材总件数。
    pub items_used: u32,
}

/// 单个玩家的饮食、营养与当前加成只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerDietView {
    /// 玩家编号。
    pub player: u32,
    /// 当前饱食度条（宽松模式下为 `0`）。
    pub hunger_bar: u8,
    /// 饥饿状态评级，宽松模式下为 `None`。
    pub status: Option<HungerStatus>,
    /// 空腹惩罚状态。
    pub zero_effect: ZeroEffect,
    /// 谷物、果蔬、肉蛋、乳品四类营养值（`0..=100`）。
    pub nutrients: [u8; 4],
    /// 最近 12 餐内吃过的不同菜品数量。
    pub variety_distinct: u32,
    /// 多样性增益档位（`0..=3`）。
    pub variety_tier: u8,
    /// 当前生效的营养与多样性合并增益。
    pub buffs: Buffs,
}

/// 饮食与厨房系统可跨线程读取的只读快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DietSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前世界饥饿难度档位。
    pub intensity: Intensity,
    /// 当前生效的营养与多样性规则开关。
    pub rules: DietRules,
    /// 已登记玩家数。
    pub player_count: usize,
    /// 厨房当前可用水箱储量，单位微升。
    pub kitchen_water_micro: u32,
    /// 厨房当前关联橱柜总数。
    pub kitchen_cabinets: usize,
    /// 累计进食次数。
    pub total_meals_eaten: u64,
    /// 累计烹调次数。
    pub total_cooked: u64,
    /// 全部玩家饮食视图，按玩家编号升序。
    pub players: Vec<PlayerDietView>,
}

impl Default for DietSnapshot {
    fn default() -> Self {
        Self {
            now_ms: 0,
            intensity: Intensity::Standard,
            rules: DietRules {
                nutrients: true,
                variety: true,
            },
            player_count: 0,
            kitchen_water_micro: 0,
            kitchen_cabinets: 0,
            total_meals_eaten: 0,
            total_cooked: 0,
            players: Vec::new(),
        }
    }
}

pub(crate) struct PlayerDiet {
    pub hunger: Hunger,
    pub nutrients: Nutrients,
    pub variety: Variety,
    pub bag: BTreeMap<String, u32>,
}
