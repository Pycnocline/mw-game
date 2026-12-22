//! 恒星熔炉的核心（终局 02）：燃烧档、核温、连续耗燃料和星痕里程碑。
//!
//! 燃料按游戏时间连续扣除。每毫秒向累加器加 `10 × k² × (100 − 节约%)`，累加器每满
//! [`DIVISOR`] 就扣一份，不足一份的部分留在累加器里，随存档保存。

/// 累加器每份燃料的除数：60,000 毫秒 × 100（百分数）。
pub const DIVISOR: u64 = 6_000_000;
/// 熄火后再点火的基础费用，份。
pub const IGNITE_FUEL: u64 = 100;
/// 燃烧档范围。
pub const MAX_LEVEL: u8 = 5;

/// 升级节点折算出的加成，由 [`crate::star_upgrades`] 给出。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Perks {
    pub smelt_parallel_k: bool,
    pub melt_parallel_k: bool,
    pub plasma_parallel: u32,
    pub cycle_cut_pct: u32,
    pub fuel_saving_pct: u32,
    pub ignite_discount: u64,
    pub heat_bonus: u32,
    pub fast_marks: bool,
}

impl Perks {
    /// 每份星痕点所需的燃料（份）。
    pub fn fuel_per_point(&self) -> u64 {
        if self.fast_marks {
            800
        } else {
            1000
        }
    }
}

/// 点火失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IgniteError {
    /// 库存的燃料不够点火费，缺几份。
    NeedFuel { missing: u64 },
    /// 燃烧档不在 1 到 5。
    BadLevel,
}

/// 可存档的核心状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CoreSaved {
    pub lit: bool,
    pub level: u8,
    pub stock: u64,
    pub acc: u64,
    pub burned: u64,
    pub batches: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Core {
    s: CoreSaved,
}

impl Core {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lit(&self) -> bool {
        self.s.lit
    }

    pub fn level(&self) -> u8 {
        self.s.level
    }

    pub fn stock(&self) -> u64 {
        self.s.stock
    }

    pub fn burned(&self) -> u64 {
        self.s.burned
    }

    /// 累计完成批数。
    pub fn batches(&self) -> u64 {
        self.s.batches
    }

    pub fn acc(&self) -> u64 {
        self.s.acc
    }

    /// 核温（度）：5,000 + 2,000 × k，加上节点加成。熄火时为 0。
    pub fn temp(&self, perks: &Perks) -> u32 {
        if !self.s.lit {
            return 0;
        }
        5_000 + 2_000 * self.s.level as u32 + perks.heat_bonus
    }

    /// 向核心供燃料。
    pub fn feed(&mut self, n: u64) {
        self.s.stock += n;
    }

    /// 点火并设定燃烧档，从库存扣点火费。失败时不改变任何状态。
    pub fn ignite(&mut self, level: u8, perks: &Perks) -> Result<(), IgniteError> {
        if !(1..=MAX_LEVEL).contains(&level) {
            return Err(IgniteError::BadLevel);
        }
        let cost = IGNITE_FUEL.saturating_sub(perks.ignite_discount);
        if self.s.stock < cost {
            return Err(IgniteError::NeedFuel {
                missing: cost - self.s.stock,
            });
        }
        self.s.stock -= cost;
        self.s.lit = true;
        self.s.level = level;
        Ok(())
    }

    /// 换档立即生效。熄火时无效，返回 `false`。
    pub fn set_level(&mut self, level: u8) -> bool {
        if !self.s.lit || !(1..=MAX_LEVEL).contains(&level) {
            return false;
        }
        self.s.level = level;
        true
    }

    /// 烧 `ms` 毫秒。燃料耗尽时在恰好无法再扣的那一毫秒熄火，返回实际烧的毫秒数。
    pub fn burn(&mut self, ms: u32, perks: &Perks) -> u32 {
        if !self.s.lit {
            return 0;
        }
        let k = self.s.level as u64;
        let rate = 10 * k * k * (100 - perks.fuel_saving_pct.min(100) as u64);
        if rate == 0 {
            return ms;
        }
        let total = self.s.acc + rate * ms as u64;
        let units = total / DIVISOR;
        if units <= self.s.stock {
            self.s.stock -= units;
            self.s.burned += units;
            self.s.acc = total % DIVISOR;
            return ms;
        }
        // 第 stock+1 份在累计到 (stock+1) × DIVISOR 时欠账，那一毫秒熄火。
        let cap = (self.s.stock + 1) * DIVISOR;
        let used = (cap - self.s.acc).div_ceil(rate) as u32 - 1;
        self.s.burned += self.s.stock;
        self.s.stock = 0;
        self.s.acc = 0;
        self.s.lit = false;
        used.min(ms)
    }

    pub fn count_batches(&mut self, n: u64) {
        self.s.batches += n;
    }

    /// 已得星痕点：燃料里程碑加上每 5,000 批一点。
    pub fn points_earned(&self, perks: &Perks) -> u64 {
        self.s.burned / perks.fuel_per_point() + self.s.batches / 5_000
    }

    /// 下一点的剩余量：（燃料份数，批数）。
    pub fn to_next(&self, perks: &Perks) -> (u64, u64) {
        let per = perks.fuel_per_point();
        (per - self.s.burned % per, 5_000 - self.s.batches % 5_000)
    }

    pub fn save(&self) -> CoreSaved {
        self.s
    }

    pub fn load(&mut self, mut s: CoreSaved) {
        // 存档里的越界值收回合法范围，免得推进时溢出。
        s.level = s.level.min(MAX_LEVEL);
        s.acc %= DIVISOR;
        s.stock = s.stock.min(u64::MAX / 2);
        s.burned = s.burned.min(u64::MAX / 2);
        s.batches = s.batches.min(u64::MAX / 2);
        self.s = s;
    }
}
