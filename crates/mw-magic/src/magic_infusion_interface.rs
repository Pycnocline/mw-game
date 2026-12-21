//! 注谐台与谐罐：谐罐容量与单一谐质、注谐台按档位的供料速率、从罐里给注谐进度供料。
//!
//! 整数运算、只用游戏时间；供料按毫单位累计，只保留不满 1 谐的零头，
//! 一次长推进与多次短推进的结果相同。

use crate::essence::{Essence, Spectrum};
use crate::infusion::Infusion;

/// 普通谐罐容量。
pub const TANK_CAP_NORMAL: u32 = 64;
/// 加固谐罐容量。
pub const TANK_CAP_REINFORCED: u32 = 256;
/// 一级注谐台每秒供料量（首件）。
pub const RATE_T1: u64 = 5;
/// 二级注谐台每秒供料量。
pub const RATE_T2: u64 = 10;

/// 注谐台每秒从罐里取用的谐数。三级接存储网络与机械臂全自动运行，说明列没有速率，
/// 返回 `None`；档位只有 1 至 3。
pub fn table_rate(tier: u8) -> Option<u64> {
    match tier {
        1 => Some(RATE_T1),
        2 => Some(RATE_T2),
        _ => None,
    }
}

/// 谐罐：一罐只装一种谐质，倒空后可换种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tank {
    cap: u32,
    kind: Option<Essence>,
    amount: u32,
}

impl Tank {
    /// 普通谐罐，容量 64。
    pub fn normal() -> Tank {
        Self::with_cap(TANK_CAP_NORMAL)
    }

    /// 加固谐罐，容量 256，进出规则与普通罐相同。
    pub fn reinforced() -> Tank {
        Self::with_cap(TANK_CAP_REINFORCED)
    }

    fn with_cap(cap: u32) -> Tank {
        Tank {
            cap,
            kind: None,
            amount: 0,
        }
    }

    /// 罐里的谐质与数量，空罐为 `None`。
    pub fn content(&self) -> Option<(Essence, u32)> {
        self.kind.map(|k| (k, self.amount))
    }

    /// 容量。
    pub fn cap(&self) -> u32 {
        self.cap
    }

    /// 灌入 `n` 谐，返回没装下的数量：装了别种或已满的部分不收。
    pub fn fill(&mut self, e: Essence, n: u32) -> u32 {
        if self.kind.is_some_and(|k| k != e) {
            return n;
        }
        let take = n.min(self.cap - self.amount);
        if take > 0 {
            self.kind = Some(e);
            self.amount += take;
        }
        n - take
    }

    /// 取出至多 `n` 谐，返回实际取出量；取空后不再限定种类。
    pub fn drain(&mut self, n: u32) -> u32 {
        let got = n.min(self.amount);
        self.amount -= got;
        if self.amount == 0 {
            self.kind = None;
        }
        got
    }
}

/// 注谐台的供料器：按档位速率从罐里给一次注谐供料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feeder {
    rate: u64,
    carry_milli: u64,
}

impl Feeder {
    /// 按档位建供料器；三级没有速率时返回 `None`。
    pub fn for_tier(tier: u8) -> Option<Feeder> {
        table_rate(tier).map(|rate| Feeder {
            rate,
            carry_milli: 0,
        })
    }

    /// 不满 1 谐的零头（毫单位，只读，供宿主存档）。
    pub fn carry_milli(&self) -> u64 {
        self.carry_milli
    }

    /// 从存档重建：档位与零头。零头必须小于 1000。
    pub fn restore(tier: u8, carry_milli: u64) -> Option<Feeder> {
        let mut f = Self::for_tier(tier)?;
        (carry_milli < 1000).then(|| {
            f.carry_milli = carry_milli;
            f
        })
    }

    /// 推进 `dt_ms`：本次额度是每秒速率乘时间，取的是罐里谐质且注谐仍缺的部分；
    /// 额度用不上不累积，只带走不满 1 谐的零头。返回注谐是否已全部到齐。
    pub fn step(&mut self, dt_ms: u64, inf: &mut Infusion, tank: &mut Tank) -> bool {
        let milli = self.carry_milli + self.rate * dt_ms;
        self.carry_milli = milli % 1000;
        let allowance = u32::try_from(milli / 1000).unwrap_or(u32::MAX);
        if let Some((kind, have)) = tank.content() {
            let want = inf.missing()[kind];
            let take = want.min(allowance).min(have);
            let mut supply = Spectrum::default();
            supply[kind] = tank.drain(take);
            return inf.pull(&mut supply);
        }
        inf.done()
    }
}
