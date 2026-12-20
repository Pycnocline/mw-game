//! 饮食域的意图与计划：纯数据，由操作表生成。

use mw_diet::Category;
use mw_runtime::action::ResKey;

/// 饮食域的操作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// 推进游戏时间：饱腹与营养按游戏毫秒衰减，拆成任意几段结果相同。
    ///
    /// `sprinting` 仅供编排层记录意图，现有规则里疾跑不加快衰减，所以不影响状态；
    /// 疾跑限制只经 [`crate::DietRead::limits`] 读出。创造模式下不衰减。
    Elapse {
        /// 本段游戏毫秒。
        dt_ms: u64,
        /// 本段是否在疾跑。
        sprinting: bool,
    },
    /// 吃一份食物。饱腹已满、轻松强度、非食物、创造模式均拒绝。
    ///
    /// 食物的饱足与营养类别取自视图的物品定义，键里的附加数据不参与。
    /// 这里不扣物品：背包扣一件由 `mw-mod-player` 的 `Take`（`Burn(Consume)`）在编排层完成，
    /// 本域账为空。
    Eat {
        /// 所食物品键。
        food: ResKey,
    },
    /// 按当前强度补满饱腹条，保留营养与用餐历史。创造模式也可补满。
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
    /// 不改状态（创造模式或零毫秒）。
    Noop,
    /// 推进游戏毫秒。
    Elapse(u64),
    /// 进食，物品键、基础饱足与营养类别已从定义解出。
    Eat {
        /// 菜品键，用于多样性记录。
        key: String,
        /// 基础饱足点数。
        satiety: u32,
        /// 营养类别。
        groups: Vec<Category>,
    },
    /// 补满饱腹。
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
