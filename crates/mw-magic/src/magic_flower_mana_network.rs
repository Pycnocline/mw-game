//! 小型发生器与光束传能：按件燃烧的发生器、灰渣炉、温差桩、光束中继与分流镜。
//!
//! 整数运算、只用游戏时间；能量以毫单位计，一次长推进与多次短推进的总量相同。
//! 数值来自登记册说明列，标“提议”的在分片里标 `provisional`。

const MILLI: u64 = 1000;

/// 灰渣炉每秒输出的能量（有燃料时）。
pub const ASH_BURNER_OUT: u64 = 8;
/// 秸秆炉每件作物残渣的能量（提议）。
pub const CHAFF_ENERGY: u64 = 20;
/// 熔渣堆每件冶炼炉渣的能量（提议）。
pub const SLAG_ENERGY: u64 = 30;
/// 衰谐堆每谐游离谐的能量。
pub const DECAY_ENERGY: u64 = 10;
/// 三种按件燃烧的发生器每秒至多烧掉的件数。
pub const MAX_ITEMS_PER_S: u64 = 1;
/// 温差桩每多少度温差每秒出 1 能量。
pub const DEGREES_PER_UNIT: u64 = 100;
/// 光束中继每段最长格数。
pub const BEAM_MAX_LEN: u32 = 12;
/// 光束损耗的分母：每段损失 1/20。
pub const BEAM_LOSS_DEN: u64 = 20;

/// 灰渣炉在 `dt_ms` 内的输出（毫单位）：有石粉或尾砂就每秒 8，否则 0。
pub fn ash_burner_milli(has_fuel: bool, dt_ms: u64) -> u64 {
    if has_fuel {
        ASH_BURNER_OUT * dt_ms
    } else {
        0
    }
}

/// 温差桩在 `dt_ms` 内的输出（毫单位）：每满 100 度温差每秒 1 能量，不足 100 度不出；
/// 冷侧不低于热侧时为 0。
pub fn thermal_pile_milli(hot: u64, cold: u64, dt_ms: u64) -> u64 {
    hot.saturating_sub(cold) / DEGREES_PER_UNIT * dt_ms
}

/// 按件燃烧的发生器（秸秆炉、熔渣堆、衰谐堆）：每秒至多烧 1 件，
/// 一件释放的能量先进储备，再随取用放出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemBurner {
    energy_per_item: u64,
    /// 等待燃烧的件数（衰谐堆里是谐）。
    pub items: u64,
    reserve: u64,
}

impl ItemBurner {
    /// 秸秆炉：每件 20 能量。
    pub fn chaff(items: u64) -> ItemBurner {
        Self::with(CHAFF_ENERGY, items)
    }

    /// 熔渣堆：每件 30 能量。
    pub fn slag(items: u64) -> ItemBurner {
        Self::with(SLAG_ENERGY, items)
    }

    /// 衰谐堆：每谐 10 能量。
    pub fn decay(essence: u64) -> ItemBurner {
        Self::with(DECAY_ENERGY, essence)
    }

    fn with(energy_per_item: u64, items: u64) -> ItemBurner {
        ItemBurner {
            energy_per_item,
            items,
            reserve: 0,
        }
    }

    /// 每秒最大输出：每秒 1 件乘每件能量。
    pub fn max_output(&self) -> u64 {
        MAX_ITEMS_PER_S * self.energy_per_item
    }

    /// 取用 `power` 单位/秒，持续 `dt_ms`，至多发生器能给的量；返回送出的毫单位。
    /// 按需整件燃烧，所以一次长取用与多次短取用送出的总量相同。
    pub fn draw(&mut self, power: u64, dt_ms: u64) -> u64 {
        let unit = self.energy_per_item * MILLI;
        let cap = self.max_output() * dt_ms;
        let stock = self.reserve + self.items * unit;
        let got = (power.min(self.max_output()) * dt_ms).min(cap).min(stock);
        let mut need = got.saturating_sub(self.reserve);
        self.reserve -= got - need;
        while need > 0 {
            self.items -= 1;
            let now = need.min(unit);
            self.reserve = unit - now;
            need -= now;
        }
        got
    }
}

/// 一段光束线路是否合法：1 至 12 格。
pub fn segment_ok(len: u32) -> bool {
    (1..=BEAM_MAX_LEN).contains(&len)
}

/// 光束中继：每段损失 1/20，损失不足 1 的零头（按 1/20 单位计）留在中继里带到下一次，
/// 长期总量守恒。余数随存档保存。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Relay {
    rem: u64,
}

impl Relay {
    /// 用保存的余数恢复。
    pub fn from_state(rem: u64) -> Relay {
        Relay { rem }
    }

    /// 要存档的余数（小于 20）。
    pub fn state(&self) -> u64 {
        self.rem
    }

    /// 通过一段，返回到达下一段的能量。
    pub fn pass(&mut self, amount: u64) -> u64 {
        let t = amount * (BEAM_LOSS_DEN - 1) + self.rem;
        self.rem = t % BEAM_LOSS_DEN;
        t / BEAM_LOSS_DEN
    }
}

/// 光束分流镜：一入二出，先按中继规则损耗，再两路各得一半，奇数的余 1 留在镜内。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Splitter {
    relay: Relay,
    kept: u64,
}

impl Splitter {
    /// 用保存的状态恢复：（损耗余数，镜内留存）。
    pub fn from_state(loss_rem: u64, kept: u64) -> Splitter {
        Splitter {
            relay: Relay::from_state(loss_rem),
            kept,
        }
    }

    /// 要存档的状态：（损耗余数，镜内留存）。
    pub fn state(&self) -> (u64, u64) {
        (self.relay.state(), self.kept)
    }

    /// 输入 `amount`，返回两路各得的能量。
    pub fn pass(&mut self, amount: u64) -> (u64, u64) {
        let total = self.relay.pass(amount) + self.kept;
        self.kept = total % 2;
        (total / 2, total / 2)
    }
}
