//! 裂变堆芯后期内容：衰变热电池与衰变芯块、热均衡块、冷却剂缓存块、堆壳加固板、
//! 燃料棒接口、乏燃料储运桶、堆芯信号口与蒸汽口。
//!
//! 纯整数逻辑，只依赖传入的毫秒步长。热量用毫热（1 热 = 1000 毫热）计，
//! 因此“每秒 6 热”恰好是每毫秒 6 毫热，不丢余量。

use crate::power_fission_core::SHELL_CAPACITY_HEAT;

/// 衰变热电池输出上限（单位/秒）。
pub const DECAY_OUTPUT_CAP: u64 = 30;
/// 热均衡块每秒最多搬运的热量。
pub const EXCHANGER_HEAT_PER_S: u64 = 6;
/// 冷却剂缓存块最多一次性吸收的热量。
pub const COOLANT_CELL_HEAT: u64 = 600;
/// 堆壳加固板给堆壳增加的容量（热）。
pub const PLATING_HEAT: u64 = 500;
/// 新燃料棒满功率可用秒数。
pub const FRESH_ROD_SECONDS: u64 = 7_200;

/// 衰变芯块：带初始强度和半衰期，强度每满一个半衰期减半并向下取整，不连续衰减。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecayPellet {
    /// 初始强度。
    pub initial: u64,
    /// 半衰期（毫秒），0 视为不衰减。
    pub half_life_ms: u64,
}

impl DecayPellet {
    /// 放置 `age_ms` 毫秒后的强度；每满一个半衰期折半并向下取整。
    pub fn strength_at(&self, age_ms: u64) -> u64 {
        if self.half_life_ms == 0 {
            return self.initial;
        }
        let halvings = age_ms / self.half_life_ms;
        if halvings >= 64 {
            0
        } else {
            self.initial >> halvings
        }
    }
    /// 强度是否已降到 `threshold` 以下（此后算失效芯块，阈值由化工篇确定）。
    pub fn is_spent(&self, age_ms: u64, threshold: u64) -> bool {
        self.strength_at(age_ms) < threshold
    }
}

/// 衰变热电池输出（单位/秒）：强度乘系数（千分比，待定，由调用方给出），上限 30。
pub fn decay_output(strength: u64, coeff_permille: u64) -> u64 {
    (strength.saturating_mul(coeff_permille) / 1000).min(DECAY_OUTPUT_CAP)
}

/// 热均衡块推进 `ms` 毫秒：把相邻两格（毫热）拉平，每毫秒最多搬 6 毫热、不耗损，
/// 不会越过平均值。返回新的（甲，乙），总和不变。
pub fn equalize(a_mheat: u64, b_mheat: u64, ms: u64) -> (u64, u64) {
    let (hi, lo, swapped) = if a_mheat >= b_mheat {
        (a_mheat, b_mheat, false)
    } else {
        (b_mheat, a_mheat, true)
    };
    let moved = ((hi - lo) / 2).min(EXCHANGER_HEAT_PER_S.saturating_mul(ms));
    let (hi, lo) = (hi - moved, lo + moved);
    if swapped {
        (lo, hi)
    } else {
        (hi, lo)
    }
}

/// 冷却剂缓存块：一次性吸收最多 600 热，吸满后变成失效块。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoolantCell {
    absorbed: u64,
}

impl CoolantCell {
    /// 吸收 `heat`，返回没吸下的部分。
    pub fn absorb(&mut self, heat: u64) -> u64 {
        let take = heat.min(COOLANT_CELL_HEAT - self.absorbed);
        self.absorbed += take;
        heat - take
    }
    /// 已吸收的热量。
    pub fn absorbed(&self) -> u64 {
        self.absorbed
    }
    /// 是否已吸满（失效，取出可回收）。
    pub fn is_spent(&self) -> bool {
        self.absorbed >= COOLANT_CELL_HEAT
    }
}

/// 装有 `plates` 块加固板时的堆壳容量（热）。
pub fn shell_capacity(plates: u64) -> u64 {
    SHELL_CAPACITY_HEAT + PLATING_HEAT * plates
}

/// 燃料棒接口 / 乏燃料储运桶共用的按种类计数的容器。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RodStore {
    fresh: u64,
    spent_rods: u64,
    spent_pellets: u64,
    capacity: Option<u64>,
}

impl RodStore {
    /// 新容器；`capacity` 为总件数上限，`None` 表示无上限（容量说明未给出）。
    pub fn new(capacity: Option<u64>) -> Self {
        Self {
            capacity,
            ..Self::default()
        }
    }
    fn total(&self) -> u64 {
        self.fresh + self.spent_rods + self.spent_pellets
    }
    fn room(&self) -> u64 {
        self.capacity
            .map_or(u64::MAX, |c| c.saturating_sub(self.total()))
    }
    /// 放入新燃料棒，返回实际放入数。
    pub fn put_fresh(&mut self, n: u64) -> u64 {
        let k = n.min(self.room());
        self.fresh += k;
        k
    }
    /// 放入乏燃料棒，返回实际放入数。
    pub fn put_spent_rod(&mut self, n: u64) -> u64 {
        let k = n.min(self.room());
        self.spent_rods += k;
        k
    }
    /// 放入失效芯块，返回实际放入数。
    pub fn put_spent_pellet(&mut self, n: u64) -> u64 {
        let k = n.min(self.room());
        self.spent_pellets += k;
        k
    }
    /// 取出新燃料棒，返回实际取出数。
    pub fn take_fresh(&mut self, n: u64) -> u64 {
        let k = n.min(self.fresh);
        self.fresh -= k;
        k
    }
    /// 取出乏燃料棒，返回实际取出数。
    pub fn take_spent_rod(&mut self, n: u64) -> u64 {
        let k = n.min(self.spent_rods);
        self.spent_rods -= k;
        k
    }
    /// 库存（新燃料棒，乏燃料棒，失效芯块）。
    pub fn counts(&self) -> (u64, u64, u64) {
        (self.fresh, self.spent_rods, self.spent_pellets)
    }
}

/// 堆芯状态信号：温度千分比（相对堆壳容量，上限 1000）与是否运行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreSignal {
    /// 堆壳热量占容量的千分比，向下取整，最大 1000。
    pub temperature_permille: u64,
    /// 是否在运行（收到启动信号且未被停止）。
    pub running: bool,
}

/// 堆芯信号口：收启停信号，输出温度与状态。`plates` 为加固板块数。
pub fn signal_out(heat: u64, plates: u64, start_signal: bool) -> CoreSignal {
    let cap = u128::from(shell_capacity(plates));
    CoreSignal {
        temperature_permille: (u128::from(heat) * 1000 / cap).min(1000) as u64,
        running: start_signal,
    }
}

/// 堆芯蒸汽口：把多余热量按换算比变成蒸汽（毫升）。换算比待定，由调用方以每热毫升数给出。
pub fn steam_from_heat(excess_heat: u64, ml_per_heat: u64) -> u64 {
    excess_heat.saturating_mul(ml_per_heat)
}
