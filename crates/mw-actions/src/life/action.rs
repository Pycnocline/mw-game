//! 生命与世界类操作的请求。

use mw_mod_vitals::{DamageSource, Surroundings};
use mw_runtime::action::Pin;

/// 操作种类，用于查操作表。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LifeKind {
    /// 开关木门。
    Door,
    /// 睡觉。
    Sleep,
    /// 死亡遗物。
    Die,
    /// 进食。
    Eat,
    /// 受伤。
    Damage,
    /// 推进游戏时间。
    Tick,
}

/// 生命与世界类操作。作用对象的玩家取自 [`LifeRequest::player`]。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LifeAction {
    /// 切换木门，`lower` 是下半格；上下两半在同一计划里一起改。
    Door {
        /// 下半格坐标。
        lower: [i32; 3],
    },
    /// 睡在床上：绑定个人重生点；仅当宿主判定全员入睡（`all_asleep`）时才跳夜。
    Sleep {
        /// 床的方块坐标。
        bed: [i32; 3],
        /// 宿主已判定所有在线玩家都在睡觉。为真时跳夜必须成立，否则整条拒绝。
        all_asleep: bool,
    },
    /// 处理 `req.player` 的第 `seq` 次死亡：生存模式放遗物箱并搬走背包，创造模式不放箱。
    Die {
        /// 体征域给出的死亡序号。
        seq: u64,
    },
    /// 吃掉主背包第 `slot` 格的食物一份。
    Eat {
        /// 主背包格号。
        slot: u16,
    },
    /// 受到伤害，`amount` 是护甲处理后的点数。
    Damage {
        /// 点数。
        amount: u32,
        /// 来源。
        cause: DamageSource,
    },
    /// 推进 `dt_ms` 游戏毫秒：体征与饮食一起走。
    Tick {
        /// 毫秒数，不超过体征域的单次上限。
        dt_ms: u32,
        /// 周围情况；自然回复与饥饿字段以饮食限制为准，会被覆盖。
        env: Surroundings,
        /// 本段是否在疾跑。
        sprinting: bool,
        /// 本段累计的玩家活动量。
        activity: mw_mod_diet::Activity,
    },
}

impl LifeAction {
    /// 操作种类。
    pub fn kind(&self) -> LifeKind {
        match self {
            Self::Door { .. } => LifeKind::Door,
            Self::Sleep { .. } => LifeKind::Sleep,
            Self::Die { .. } => LifeKind::Die,
            Self::Eat { .. } => LifeKind::Eat,
            Self::Damage { .. } => LifeKind::Damage,
            Self::Tick { .. } => LifeKind::Tick,
        }
    }
}

/// 一次生命与世界类请求，字段含义同 [`crate::Request`]。
#[derive(Clone, Debug, PartialEq)]
pub struct LifeRequest {
    /// 作用的玩家编号。
    pub player: u64,
    /// 操作序号，幂等键的一部分。
    pub op: u64,
    /// 游戏毫秒，由宿主传入。
    pub now_ms: u64,
    /// 到达队列的序号。
    pub seq: u64,
    /// 操作本体。
    pub action: LifeAction,
    /// 客户端预期的修订。
    pub expect: Vec<Pin>,
}
