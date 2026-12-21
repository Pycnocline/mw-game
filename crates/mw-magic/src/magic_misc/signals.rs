//! 信号与失稳处置：比较器、滞回开关、阀门、失稳指示、泄放口、稳谐砖、抹净布。

/// 信号强度上限。
pub const SIGNAL_MAX: u32 = 15;
/// 失稳指示灯满格的计数。
pub const INSTABILITY_FULL: u32 = 40;
/// 泄放口每秒至多销毁的游离谐。
pub const VENT_PER_S: u64 = 4;

/// 谐量比较器：输出 ⌊15 × 量 ÷ 容量⌋，容量为 0 输出 0，量超容量按满格。
pub fn comparator(amount: u64, capacity: u64) -> u32 {
    if capacity == 0 {
        return 0;
    }
    (u128::from(amount.min(capacity)) * u128::from(SIGNAL_MAX) / u128::from(capacity)) as u32
}

/// 滞回开关：量降到下限或以下发出需求，升到上限或以上撤销，之间保持原状。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hysteresis {
    demanding: bool,
}
impl Hysteresis {
    /// 按当前量更新并返回是否向上游发出需求；下限必须小于上限，否则保持原状。
    pub fn update(&mut self, amount: u64, low: u64, high: u64) -> bool {
        if low < high {
            if amount <= low {
                self.demanding = true;
            } else if amount >= high {
                self.demanding = false;
            }
        }
        self.demanding
    }
}

/// 谐质阀（提议）：信号强度不小于 1 放行。
pub fn valve_open(signal: u32) -> bool {
    signal >= 1
}

/// 失稳指示灯的信号：⌊15 × 计数 ÷ 40⌋，计数超过 40 按满格。
pub fn indicator_signal(count: u32) -> u32 {
    (u64::from(count.min(INSTABILITY_FULL)) * u64::from(SIGNAL_MAX) / u64::from(INSTABILITY_FULL))
        as u32
}

/// 一台注谐台的失稳状态：计数与是否停机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Table {
    count: u32,
    halted: bool,
}
impl Table {
    /// 当前失稳计数。
    pub fn count(&self) -> u32 {
        self.count
    }
    /// 是否停机。
    pub fn halted(&self) -> bool {
        self.halted
    }
    /// 宿主在判定停机时调用；停机阈值登记册没给。
    pub fn halt(&mut self) {
        self.halted = true;
    }
    /// 投入稳谐砖：计数清零并恢复开工。
    pub fn add_brick(&mut self) {
        self.count = 0;
        self.halted = false;
    }
}

/// 游离谐泄放口（提议）：玩家明确允许后才销毁；每销毁 1 谐使所属注谐台失稳计数 +1，每秒至多 4 谐。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vent {
    carry_ms: u64,
}
impl Vent {
    /// 推进 `dt_ms` 并尝试销毁 `offered` 个游离谐，返回实际销毁数。每个满秒给 4 谐额度，
    /// 不满一秒的时间留到下次；未允许时不销毁、不累计时间。
    pub fn step(&mut self, dt_ms: u64, allowed: bool, offered: u64, table: &mut Table) -> u64 {
        if !allowed {
            return 0;
        }
        let total = self.carry_ms + dt_ms;
        self.carry_ms = total % 1000;
        let gone = offered.min(total / 1000 * VENT_PER_S);
        table.count = table.count.saturating_add(gone as u32);
        gone
    }
}

/// 一台装置上的绑定与频码标记。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// 中继口绑定。
    pub relay: Option<u32>,
    /// 共享箱频码。
    pub freq: Option<u32>,
    /// 谐场核归属。
    pub core_owner: Option<u32>,
    /// 失稳计数。
    pub instability: u32,
}

/// 抹净布（提议）：一次性清除中继绑定、频码与谐场核归属，不清失稳计数，也不返还成本。
pub fn cleanse(m: &mut Marks) {
    m.relay = None;
    m.freq = None;
    m.core_owner = None;
}
