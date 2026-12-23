//! 域意图：谁、对哪个修订、做什么。

use mw_vitals::{DamageSource, Hit, Surroundings};

/// 体征域的操作。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// 受到伤害，`amount` 是护甲处理之后实际受到的点数，至少 1。
    /// 创造模式与无敌时间内只有 [`DamageSource::Command`] 生效；其余视为无效果，不拒绝。
    Damage {
        /// 实际点数。
        amount: u32,
        /// 来源。
        cause: DamageSource,
    },
    /// 回复生命，至少 1。死亡后无效果。
    Heal {
        /// 点数。
        amount: u32,
    },
    /// 推进 `dt_ms` 游戏毫秒，期间环境不变。至多 [`crate::MAX_TICK_MS`]，更长由宿主切分。
    Tick {
        /// 毫秒数。
        dt_ms: u32,
        /// 周围情况，由宿主按世界判断。
        env: Surroundings,
    },
    /// 重生：满生命、满氧气、不再着火，保留创造标记与死亡序号。仅死亡后可用。
    Respawn,
    /// 打开或关闭创造模式免伤。能否进入创造由宿主授权，本域不判。
    SetCreative(bool),
    /// 标记第 `seq` 次死亡的遗物已编排，仅当前死亡（死亡中且序号相符）且尚未标记时可用。
    MarkRelic {
        /// 死亡序号。
        seq: u64,
    },
}

/// 域意图。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intent {
    /// 玩家号。
    pub player: u64,
    /// 客户端预期的玩家修订。`Some` 且与当前不符则 `Reject::Stale`。
    pub expect_rev: Option<u64>,
    /// 操作。
    pub op: Op,
}

/// 一次死亡事件。编排层按 `(player, seq)` 只处理一次。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Death {
    /// 玩家号。
    pub player: u64,
    /// 该玩家的死亡序号，从 1 起单调递增。
    pub seq: u64,
    /// 致死的来源。
    pub source: DamageSource,
}

/// 一次操作的可观察结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// 实际生效的伤害，先发生的在前。
    pub hits: Vec<Hit>,
    /// 本次操作自然回复的生命点数。
    pub healed: u32,
    /// 本次操作中发生的死亡，至多一次。
    pub death: Option<Death>,
}

/// 体征域的计划：已核对的玩家、操作与核对时的预测结果，纯数据。
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// 玩家号。
    pub player: u64,
    /// 操作。
    pub op: Op,
    /// 在核对时的状态上预测的结果；`apply` 在暂存叠加后重新计算，以暂存为准。
    pub outcome: Outcome,
}
