//! 经济、奖励袋与奖杯系统的只读视图与事件结构。

/// 玩家在工分兑换表购买物品后向同刻后续阶段发出的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExchangeBought {
    /// 购买的玩家编号。
    pub player: u64,
    /// 兑换条目编号。
    pub entry_id: String,
    /// 交付的物品键名。
    pub item: String,
    /// 实际交付总数。
    pub count: u32,
}

/// 玩家获发一只奖励袋后发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BagIssued {
    /// 领取的玩家编号。
    pub player: u64,
    /// 奖励袋等级。
    pub tier: u8,
    /// 该玩家该等级下的唯一序号。
    pub seq: u64,
    /// 是否命中稀有组别（含第 10 袋保底）。
    pub rare: bool,
}

/// 玩家首次成功开启奖励袋并入库物品后发出的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BagOpened {
    /// 开启的玩家编号。
    pub player: u64,
    /// 奖励袋等级。
    pub tier: u8,
    /// 奖励袋序号。
    pub seq: u64,
    /// 实际开出的物品清单。
    pub items: Vec<(String, u32)>,
}

/// 玩家获得里程碑奖杯后发出的事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrophyAwarded {
    /// 奖杯标识。
    pub id: String,
    /// 获奖玩家编号。
    pub player: u64,
    /// 获奖当日天数。
    pub day: u32,
}

/// 单个玩家的工分与阶段进度只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountView {
    /// 玩家编号。
    pub player: u64,
    /// 当前剩余工分余额。
    pub coins: u64,
    /// 当前已解锁的主线阶段等级。
    pub stage: u8,
}

/// 经济、奖励袋与奖杯系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EconomySnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前结算的游戏日序号。
    pub day: u32,
    /// 已建账玩家数。
    pub account_count: usize,
    /// 全服在账工分总量。
    pub total_coins: u64,
    /// 累计通过工分兑换购得的物品总数。
    pub total_bought: u64,
    /// 累计发放的奖励袋总数。
    pub total_bags_issued: u64,
    /// 累计首次开启的奖励袋总数。
    pub total_bags_opened: u64,
    /// 已颁发的奖杯总数。
    pub trophy_count: usize,
    /// 全部玩家账本只读视图，按玩家编号升序。
    pub accounts: Vec<AccountView>,
    /// 任务名、进度、完成者与领取标志。
    pub goals: std::collections::BTreeMap<String, (u32, Option<u64>, bool)>,
    /// 队伍钱包余额。
    pub team_coins: u64,
    /// 已解锁的配方标识。
    pub unlocked_recipes: std::collections::BTreeSet<String>,
    /// 后期任务：进度、完成者与是否已被团队领取（每人一份的任务按全队一份之外不计）。
    pub later_goals: std::collections::BTreeMap<String, (u32, Option<u64>)>,
    /// 已经颁发的奖杯详情。
    pub trophies: Vec<mw_economy::Award>,
    /// 按玩家标识查询待领物品与引导。
    pub players: std::collections::BTreeMap<u64, crate::PlayerView>,
}
