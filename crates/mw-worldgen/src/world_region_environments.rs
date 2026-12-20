//! 外域环境内容组（world-region-environments）：区域环境属性、防护额度的消耗与恢复、
//! 设备适配检查和密封舱气源消耗。全程整数，时间单位为游戏毫秒，额度按千分之一计，
//! 因此任意拆分更新步长得到相同结果。

/// 防护额度上限。
pub const QUOTA_CAP: u64 = 600;
/// 密封舱或载具内每秒恢复的额度。
pub const RECOVER_PER_S: u64 = 20;

/// 温度带。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temp {
    /// 寒。
    Cold,
    /// 温，本土。
    Mild,
    /// 炽。
    Hot,
}

/// 气压。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressure {
    /// 无。
    None,
    /// 稀。
    Thin,
    /// 常，本土。
    Normal,
    /// 厚。
    Thick,
}

/// 区域声明的三项环境属性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionEnv {
    /// 温度带。
    pub temp: Temp,
    /// 气压。
    pub pressure: Pressure,
    /// 辐照等级，0 至 3。
    pub radiation: u8,
}

/// 本土环境：温、常、0。
pub const HOME: RegionEnv = RegionEnv {
    temp: Temp::Mild,
    pressure: Pressure::Normal,
    radiation: 0,
};

/// 区域声明是否合法：辐照不超过 3，且与每个已开放区域至少有一项属性不同。
pub fn declaration_ok(env: &RegionEnv, open: &[RegionEnv]) -> bool {
    env.radiation <= 3 && open.iter().all(|o| o != env)
}

/// 防护服当前装备的部件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Suit {
    /// 是否有隔热部件。
    pub insulation: bool,
    /// 是否有密封部件。
    pub seal: bool,
    /// 屏蔽部件的等级，0 表示没有。
    pub shield: u8,
}

/// 未防护等级之和：温度带、气压不匹配各 1 级，辐照按缺少的级数。
pub fn unprotected(env: &RegionEnv, suit: &Suit) -> u32 {
    u32::from(env.temp != Temp::Mild && !suit.insulation)
        + u32::from(env.pressure != Pressure::Normal && !suit.seal)
        + u32::from(env.radiation.saturating_sub(suit.shield))
}

/// 户外每秒消耗的额度：1 + 未防护等级之和。
pub fn drain_per_s(env: &RegionEnv, suit: &Suit) -> u64 {
    1 + u64::from(unprotected(env, suit))
}

/// 玩家所在位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// 外域户外，消耗额度。
    Outdoors,
    /// 密封舱或载具内，恢复额度。
    Shelter,
}

/// 防护额度，按千分之一额度存放。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    milli: u64,
}

impl Quota {
    /// 满额度。
    pub const fn full() -> Self {
        Self {
            milli: QUOTA_CAP * 1000,
        }
    }
    /// 当前整数额度。
    pub fn units(&self) -> u64 {
        self.milli / 1000
    }
    /// 推进 `dt_ms` 毫秒。户外把额度耗到 0 时返回自本步起点算起的送回毫秒数，
    /// 之后玩家自动回到最近的舱室或载具，背包不变，没有其他后果。
    pub fn step(&mut self, env: &RegionEnv, suit: &Suit, place: Place, dt_ms: u64) -> Option<u64> {
        match place {
            Place::Shelter => {
                let gain = dt_ms.saturating_mul(RECOVER_PER_S);
                self.milli = self.milli.saturating_add(gain).min(QUOTA_CAP * 1000);
                None
            }
            Place::Outdoors if self.milli > 0 => {
                let rate = drain_per_s(env, suit);
                let needed = self.milli.div_ceil(rate);
                if dt_ms >= needed {
                    self.milli = 0;
                    Some(needed)
                } else {
                    self.milli -= dt_ms * rate;
                    None
                }
            }
            Place::Outdoors => None,
        }
    }
}

/// 设备缺少的适配件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 缺隔热套。
    Insulation,
    /// 缺密封壳。
    Seal,
    /// 屏蔽层差几级。
    Shield(u8),
}

impl Missing {
    /// 给界面显示的提示，例如“屏蔽层缺 2 级”。
    pub fn message(&self) -> String {
        match self {
            Self::Insulation => "缺隔热套".to_owned(),
            Self::Seal => "缺密封壳".to_owned(),
            Self::Shield(n) => format!("屏蔽层缺 {n} 级"),
        }
    }
}

/// 设备适配检查：户外需要隔热套、密封壳和屏蔽层，设备放进密封舱（`sealed`）后只需屏蔽层。
/// 返回空表才能开工，缺失时不扣料。
pub fn fit_check(
    env: &RegionEnv,
    insulation: bool,
    seal: bool,
    shield: u8,
    sealed: bool,
) -> Vec<Missing> {
    let mut missing = vec![];
    if !sealed {
        if env.temp != Temp::Mild && !insulation {
            missing.push(Missing::Insulation);
        }
        if env.pressure != Pressure::Normal && !seal {
            missing.push(Missing::Seal);
        }
    }
    if shield < env.radiation {
        missing.push(Missing::Shield(env.radiation - shield));
    }
    missing
}

/// 密封舱每分钟气源消耗：体积向上取整到 100 格，每 100 格 1 份。
pub fn gas_per_min(volume_cells: u32) -> u32 {
    volume_cells.div_ceil(100)
}

/// 密封舱的气源账：只在密封时耗气，余数按毫秒累计，不因拆分步长丢失。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cabin {
    volume_cells: u32,
    // 单位：份 × 毫秒，每 60,000 为 1 份。
    weighted_ms: u128,
}

impl Cabin {
    /// 新建体积为 `volume_cells` 格的舱室。
    pub const fn new(volume_cells: u32) -> Self {
        Self {
            volume_cells,
            weighted_ms: 0,
        }
    }
    /// 推进 `dt_ms` 毫秒；`sealed` 为假时（舱壁被拆或断供）不耗气。
    pub fn step(&mut self, sealed: bool, dt_ms: u64) {
        if sealed {
            let cost = u128::from(gas_per_min(self.volume_cells)) * u128::from(dt_ms);
            self.weighted_ms = self.weighted_ms.saturating_add(cost);
        }
    }
    /// 已消耗的整数份气源。
    pub fn consumed_units(&self) -> u64 {
        u64::try_from(self.weighted_ms / 60_000).unwrap_or(u64::MAX)
    }
}
