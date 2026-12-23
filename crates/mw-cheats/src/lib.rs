//! 创造和调试指令的语法、取值范围与规则，单机与服务端共用。
//!
//! 客户端用 [`Cheat::line`] 把指令写成一行发给服务端，服务端用 [`Cheat::parse`] 读回来；
//! 执行成功的回执是一行 [`Done`]，客户端据此改本地手感、显示本地语言的结果。
//! 本包不认世界、背包和网络，谁能用由宿主判断。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod done;
mod parse;

pub use done::Done;

use std::ops::RangeInclusive;

/// `/speed` 接受的倍率。
pub const SPEED_RANGE: RangeInclusive<f32> = 0.1..=10.0;
/// `/tntspeed` 接受的每秒格数。
pub const TNT_SPEED_RANGE: RangeInclusive<u16> = 1..=200;

/// 游戏模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    /// 生存。
    Survival,
    /// 创造。
    Creative,
}

impl GameMode {
    /// 指令里的写法。
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
        }
    }
}

/// `/ring` 改服务端的两件事；`/ring go` 是本地算落点后传送，不在这里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingCmd {
    /// 在北边放一座现成的大环。
    Build,
    /// 拆掉现成的大环。
    Clear,
}

/// 一条创造、调试或回家指令。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cheat {
    /// 换游戏模式。
    Gamemode(GameMode),
    /// 开关飞行；`None` 为切换，只在本地有意义。
    Fly(Option<bool>),
    /// 移动速度倍率。
    Speed(f32),
    /// 重力手感，`Some(true)` 是旧的 32；`None` 为切换，只在本地有意义。
    Gravity(Option<bool>),
    /// 连锁爆炸每秒往外传多少格。
    TntSpeed(u16),
    /// 清空背包。
    Clear,
    /// 回血，不带数就回满。
    Heal(Option<u32>),
    /// 把当前位置设为重生点。
    Spawnpoint,
    /// 把当前位置记为家。
    SetHome,
    /// 回家。
    Home,
    /// 回世界出生点。
    Spawn,
    /// 开关世界的作弊，只有房主能用；`None` 为切换。
    Cheats(Option<bool>),
    /// 查看世界种子。
    Seed,
    /// 查看饮食状态。
    Diet,
    /// 在北边放一辆现成的载具，值是 `mw_vehicle_plan::PLANS` 里的编号。
    Vehicle(&'static str),
    /// 放或拆现成的大环。
    Ring(RingCmd),
}

impl Cheat {
    /// 指令名，不带斜杠。
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Gamemode(_) => "gamemode",
            Self::Fly(_) => "fly",
            Self::Speed(_) => "speed",
            Self::Gravity(_) => "gravity",
            Self::TntSpeed(_) => "tntspeed",
            Self::Clear => "clear",
            Self::Heal(_) => "heal",
            Self::Spawnpoint => "spawnpoint",
            Self::SetHome => "sethome",
            Self::Home => "home",
            Self::Spawn => "spawn",
            Self::Cheats(_) => "cheats",
            Self::Seed => "seed",
            Self::Diet => "diet",
            Self::Vehicle(_) => "vehicle",
            Self::Ring(_) => "ring",
        }
    }

    /// 是否需要创造指令权限。其余的人人可用（`/cheats` 由宿主另判房主）。
    #[must_use]
    pub fn privileged(&self) -> bool {
        !matches!(
            self,
            Self::SetHome | Self::Home | Self::Spawn | Self::Cheats(_) | Self::Seed | Self::Diet
        )
    }
}

/// 服务端记下的、移动核对要放宽的部分。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// `/fly` 开着。
    pub fly: bool,
    /// `/speed` 倍率。
    pub speed: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            fly: false,
            speed: 1.0,
        }
    }
}

impl Motion {
    /// 移动速度上限要乘的倍数；放慢时不收紧上限。
    #[must_use]
    pub fn limit_scale(&self) -> f32 {
        self.speed.max(1.0)
    }
}
