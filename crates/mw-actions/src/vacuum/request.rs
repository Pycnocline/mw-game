//! 吸物箱请求。

use mw_runtime::action::Pin;

/// 一次吸取：箱子 `chest` 吸走掉落 `drop_id`。系统发起，没有玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VacuumRequest {
    /// 吸物箱所在格。
    pub chest: [i32; 3],
    /// 候选掉落编号。
    pub drop_id: u64,
    /// 脉冲序号，游戏毫秒除以脉冲间隔；与箱子、掉落编号一起构成幂等键。
    pub pulse: u64,
    /// 游戏毫秒，由宿主传入。
    pub now_ms: u64,
    /// 吸取范围，格；任一轴上掉落所在格与箱子的距离都不得超过它。
    pub range: i32,
    /// 名单卡放行的物品名；`None` 放行全部。
    pub allow: Option<Vec<String>>,
    /// 宿主预期的修订，核对时必须仍与当前一致。
    pub expect: Vec<Pin>,
}
