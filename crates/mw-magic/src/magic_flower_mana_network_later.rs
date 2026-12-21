//! 花能网络（后续批）：腐料炉与落叶炉、元胞阵核与活格、光束探测器、远射透镜、泄放口与转台。
//!
//! 数值只取登记册说明列（均为“提议”）：腐料炉每件 15 能量、每秒至多 1 件；落叶炉每件 6 能量、
//! 每秒至多 2 件；元胞阵核 13×13 平面，存活满 5 代的活格每代产 4 能量；远射透镜每段最长 24 格、
//! 损耗 1/10（普通中继 12 格、1/20）；转台每个脉冲转 22.5 度。全部整数，无随机，只看游戏毫秒。

use crate::magic_misc::comparator;

/// 腐料炉每件废料的能量。
pub const COMPOST_ENERGY: u64 = 15;
/// 腐料炉每秒至多烧的件数。
pub const COMPOST_PER_S: u32 = 1;
/// 落叶炉每件的能量。
pub const LEAF_ENERGY: u64 = 6;
/// 落叶炉每秒至多烧的件数。
pub const LEAF_PER_S: u32 = 2;

/// 烧物品的发生器：按每秒件数限速，零头留到下次，一次长步与多次短步烧得一样多。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemBurner {
    energy: u64,
    per_s: u32,
    carry_milli: u64,
}

impl ItemBurner {
    /// 腐料炉。
    pub fn compost() -> Self {
        Self::with(COMPOST_ENERGY, COMPOST_PER_S)
    }

    /// 落叶炉。
    pub fn leaf() -> Self {
        Self::with(LEAF_ENERGY, LEAF_PER_S)
    }

    fn with(energy: u64, per_s: u32) -> Self {
        Self {
            energy,
            per_s,
            carry_milli: 0,
        }
    }

    /// 经过 `dt_ms` 毫秒，从 `stock` 件燃料里烧掉允许的件数，返回产生的能量；没料时额度不留存。
    pub fn step(&mut self, dt_ms: u64, stock: &mut u32) -> u64 {
        let budget = self.carry_milli + dt_ms * u64::from(self.per_s);
        let want = u32::try_from(budget / 1000).unwrap_or(u32::MAX);
        let burned = want.min(*stock);
        *stock -= burned;
        self.carry_milli = (budget - u64::from(burned) * 1000).min(999);
        u64::from(burned) * self.energy
    }
}

/// 发生器与反应釜争用同一堆废料：各取想要量与库存一半的较小者，剩下的给先到者。
/// 返回（发生器分到，反应釜分到）。
pub fn contend(stock: u32, burner_want: u32, reactor_want: u32, burner_first: bool) -> (u32, u32) {
    let half = stock / 2;
    let mut b = burner_want.min(half);
    let mut r = reactor_want.min(half);
    let mut left = stock - b - r;
    for first in [burner_first, !burner_first] {
        let (got, want) = if first {
            (&mut b, burner_want)
        } else {
            (&mut r, reactor_want)
        };
        let add = left.min(want - *got);
        *got += add;
        left -= add;
    }
    (b, r)
}

/// 元胞阵核的平面边长。
pub const LATTICE_SIDE: usize = 13;
/// 活格存活满几代后开始产能。
pub const MATURE_GEN: u32 = 5;
/// 成熟活格每代产的能量。
pub const CELL_ENERGY: u64 = 4;
/// 每区至多的元胞阵核数。
pub const CORES_PER_ZONE: u32 = 1;

/// 该区已有 `existing` 台元胞阵核时能否再放一台。
pub fn can_place_lattice(existing: u32) -> bool {
    existing < CORES_PER_ZONE
}

/// 元胞阵：13×13 平面，边界外视为死格；规则按邻居数。出生与存活的邻居数由规则给定。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lattice {
    age: [[u32; LATTICE_SIDE]; LATTICE_SIDE],
    birth: [bool; 9],
    survive: [bool; 9],
}

impl Lattice {
    /// 空阵与规则：`birth` 为死格出生所需的邻居数，`survive` 为活格存活所需的邻居数。
    pub fn new(birth: &[usize], survive: &[usize]) -> Self {
        let mut l = Self {
            age: [[0; LATTICE_SIDE]; LATTICE_SIDE],
            birth: [false; 9],
            survive: [false; 9],
        };
        birth
            .iter()
            .filter(|&&n| n < 9)
            .for_each(|&n| l.birth[n] = true);
        survive
            .iter()
            .filter(|&&n| n < 9)
            .for_each(|&n| l.survive[n] = true);
        l
    }

    /// 玩家手摆一个活格；越界返回 `false`。
    pub fn place(&mut self, x: usize, y: usize) -> bool {
        let ok = x < LATTICE_SIDE && y < LATTICE_SIDE;
        if ok {
            self.age[y][x] = 1;
        }
        ok
    }

    /// 某格是否活着。
    pub fn alive(&self, x: usize, y: usize) -> bool {
        self.age[y][x] > 0
    }

    /// 活格总数。
    pub fn count(&self) -> usize {
        self.age.iter().flatten().filter(|&&a| a > 0).count()
    }

    fn neighbours(&self, x: usize, y: usize) -> usize {
        let mut n = 0;
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                let inside = (0..LATTICE_SIDE as i32).contains(&nx)
                    && (0..LATTICE_SIDE as i32).contains(&ny);
                if (dx, dy) != (0, 0) && inside && self.age[ny as usize][nx as usize] > 0 {
                    n += 1;
                }
            }
        }
        n
    }

    /// 演化一代：死亡的格被移除，存活者年龄加 1，新生者年龄为 1。
    /// 返回本代产能：演化后年龄已满 5 代的活格每格 4 能量。
    pub fn step(&mut self) -> u64 {
        let mut next = [[0; LATTICE_SIDE]; LATTICE_SIDE];
        for (y, row) in next.iter_mut().enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                let n = self.neighbours(x, y);
                let a = self.age[y][x];
                *cell = match (
                    a > 0,
                    if a > 0 {
                        self.survive[n]
                    } else {
                        self.birth[n]
                    },
                ) {
                    (true, true) => a + 1,
                    (false, true) => 1,
                    _ => 0,
                };
            }
        }
        self.age = next;
        let mature = self
            .age
            .iter()
            .flatten()
            .filter(|&&a| a >= MATURE_GEN)
            .count();
        mature as u64 * CELL_ENERGY
    }
}

/// 光束线路的传输参数：每段最长格数与损耗分数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeamSpec {
    /// 每段最长格数。
    pub max_len: u32,
    /// 损耗分母（损耗为 1/分母）。
    pub loss_den: u64,
}

/// 普通光束中继：每段 12 格、损耗 1/20。
pub const BEAM_BASIC: BeamSpec = BeamSpec {
    max_len: 12,
    loss_den: 20,
};
/// 装了远射透镜的光束中继：每段 24 格、损耗 1/10。
pub const BEAM_LONG: BeamSpec = BeamSpec {
    max_len: 24,
    loss_den: 10,
};

/// 光束一段：按分数扣损耗，损耗的余数留在段内累计，长步短步总损耗一致。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BeamSegment {
    carry: u64,
}

impl BeamSegment {
    /// 传输 `amount`：超过最长格数返回 `None`，否则返回（送达量，损耗量）。
    pub fn send(&mut self, spec: BeamSpec, len: u32, amount: u64) -> Option<(u64, u64)> {
        if len > spec.max_len {
            return None;
        }
        let total = amount + self.carry;
        let loss = (total / spec.loss_den).min(amount);
        self.carry = total - loss * spec.loss_den;
        self.carry = self.carry.min(spec.loss_den - 1);
        Some((amount - loss, loss))
    }
}

/// 光束探测器：线路当前传输量占线路上限的 0-15 信号。
pub fn detector_signal(flow: u64, line_cap: u64) -> u32 {
    comparator(flow, line_cap)
}

/// 光束泄放口：吞掉线路末端多余的能量，不存储、不产生效果，返回吞掉的量。
pub fn sink_absorb(surplus: u64) -> u64 {
    surplus
}

/// 光束转台：每收到一次信号脉冲（由低变高）把所载中继转 22.5 度，十六次一圈。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turntable {
    step: u8,
    high: bool,
}

impl Turntable {
    /// 输入当前信号强度；由 0 变为非 0 才算一次脉冲，返回是否转动。
    pub fn signal(&mut self, level: u32) -> bool {
        let pulse = level > 0 && !self.high;
        self.high = level > 0;
        if pulse {
            self.step = (self.step + 1) % 16;
        }
        pulse
    }

    /// 当前朝向，单位 0.1 度：每步 225。
    pub fn heading_deci_deg(&self) -> u32 {
        u32::from(self.step) * 225
    }
}
