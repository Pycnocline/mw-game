//! 饮食域的意图与计划：纯数据，由操作表生成。

use mw_diet::{Activity, Category};
use mw_runtime::action::ResKey;

/// 饮食域的操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// 推进游戏时间：营养按游戏毫秒衰减（饱食不再被动按时间衰减）。
    ///
    /// 创造模式下不衰减。
    Elapse {
        /// 本段游戏毫秒。
        dt_ms: u64,
        /// 本段是否在疾跑（保留字段以兼容编排层，实际消耗经 [`Op::Exert`] 结算）。
        sprinting: bool,
    },
    /// 按玩家活动量累计消耗值，优先扣除饱和度再扣饱食度。创造模式下不消耗。
    Exert(Activity),
    /// 同一次操作内推进营养衰减并结算活动消耗。创造模式下无操作。
    Advance {
        /// 本段游戏毫秒。
        dt_ms: u64,
        /// 本段累计活动量。
        activity: Activity,
    },
    /// 吃一份食物。饱腹已满（除非 `always_edible`）、非食物、创造模式均拒绝。
    ///
    /// 食物的饱足、饱和度与营养类别取自视图的物品定义，键里的附加数据不参与。
    /// 这里不扣物品：背包扣一件由 `mw-mod-player` 的 `Take`（`Burn(Consume)`）在编排层完成，
    /// 本域账为空。
    Eat {
        /// 所食物品键。
        food: ResKey,
    },
    /// 补满饱腹条并重置初始饱和度，保留营养与用餐历史。创造模式也可补满。
    Refill,
}

/// 域意图：谁、对哪个修订、做什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    /// 玩家号。
    pub player: u64,
    /// 预期的玩家饮食修订。`Some` 且与当前不符则 `Reject::Stale`。
    pub expect_rev: Option<u64>,
    /// 操作。
    pub op: Op,
}

/// 已核对的动作，状态变化的全部信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// 不改状态（创造模式或零操作）。
    Noop,
    /// 推进游戏毫秒（仅营养衰减）。
    Elapse(u64),
    /// 结算活动消耗。
    Exert(Activity),
    /// 同时推进营养衰减并结算活动消耗。
    Advance {
        /// 游戏毫秒。
        dt_ms: u64,
        /// 活动量。
        activity: Activity,
    },
    /// 进食，物品键、基础饱足、饱和度、满饱食可食标记与营养类别已从定义解出。
    Eat {
        /// 菜品键，用于多样性记录。
        key: String,
        /// 基础饱足点数。
        satiety: u32,
        /// 饱和度（毫点）。
        saturation: u32,
        /// 满饱食时是否仍可食用。
        always_edible: bool,
        /// 营养类别。
        groups: Vec<Category>,
    },
    /// 补满饱腹与初始饱和度。
    Refill,
}

/// 域内计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// 玩家号。
    pub player: u64,
    /// 动作。
    pub act: Act,
}
