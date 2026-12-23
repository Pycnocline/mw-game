//! 分层储能塔（终局 04）：分层扩容、拆层保护、满仓与空仓转送、耗尽时刻与收支窗口。
//!
//! 能量按毫单位记账：每秒 1 单位的速率恰好是每毫秒 1 毫单位，所以整数毫秒推进没有取整误差。
//! 塔的并网设置（出力优先级、充电来源）沿用电力篇的储能阵列，本类型只管存量与流量。

use mw_coord::Coord;

/// 最多层数。
pub const MAX_LAYERS: u8 = 8;
const BASE_UNITS: u64 = 1_000_000_000;
const MILLI: u64 = 1000;
/// 收支窗口秒数。
pub const WINDOW_S: usize = 60;

/// 第 n 层的容量（单位）：1,000,000,000 × 4^(n − 1)。
pub fn capacity_units(layers: u8) -> u64 {
    BASE_UNITS * 4u64.pow(layers as u32 - 1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerError {
    AtMax,
    AtMin,
    /// 存量高于拆层后的容量，需先放出这么多单位。
    Drain {
        units: u64,
    },
}

/// 一次推进的实际流量，毫单位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Flow {
    pub accepted_in: u64,
    pub delivered_out: u64,
}

/// 面板上的“何时变化”。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eta {
    Steady,
    /// 还要多少毫秒充满。
    FullIn(u64),
    /// 还要多少毫秒耗尽。
    EmptyIn(u64),
}

#[derive(Clone, Debug)]
pub struct Tower {
    layers: u8,
    stored_milli: u64,
    /// 缺失稳定器的坐标；非空时塔停止输入输出，存量保留。
    pub missing: Vec<[Coord; 3]>,
    window: [i64; WINDOW_S],
    slot: usize,
    slot_ms: u32,
    elapsed_ms: u64,
}

impl Tower {
    pub fn new(layers: u8, stored_units: u64) -> Self {
        let layers = layers.clamp(1, MAX_LAYERS);
        Self {
            layers,
            stored_milli: (stored_units * MILLI).min(capacity_units(layers) * MILLI),
            missing: Vec::new(),
            window: [0; WINDOW_S],
            slot: 0,
            slot_ms: 0,
            elapsed_ms: 0,
        }
    }

    pub fn layers(&self) -> u8 {
        self.layers
    }

    pub fn capacity(&self) -> u64 {
        capacity_units(self.layers)
    }

    pub fn stored_milli(&self) -> u64 {
        self.stored_milli
    }

    pub fn stored_units(&self) -> u64 {
        self.stored_milli / MILLI
    }

    pub fn active(&self) -> bool {
        self.missing.is_empty()
    }

    /// 加一层：存量不变，容量立即提高。
    pub fn add_layer(&mut self) -> Result<(), LayerError> {
        if self.layers >= MAX_LAYERS {
            return Err(LayerError::AtMax);
        }
        self.layers += 1;
        Ok(())
    }

    /// 拆一层：存量高于拆后容量时拒绝，不丢能量。
    pub fn remove_layer(&mut self) -> Result<(), LayerError> {
        if self.layers <= 1 {
            return Err(LayerError::AtMin);
        }
        let cap = capacity_units(self.layers - 1);
        if self.stored_milli > cap * MILLI {
            return Err(LayerError::Drain {
                units: self.stored_milli.div_ceil(MILLI) - cap,
            });
        }
        self.layers -= 1;
        Ok(())
    }

    /// 某一刻的流量：`input` 为输入口可收的每秒速率，`demand` 为输出口被要求的每秒速率。
    fn rates(&self, input: u64, demand: u64) -> (u64, u64) {
        if !self.active() {
            return (0, 0);
        }
        let out = if self.stored_milli > 0 {
            demand
        } else {
            demand.min(input)
        };
        let acc = if self.stored_milli < self.capacity() * MILLI {
            input
        } else {
            input.min(out)
        };
        (acc, out)
    }

    /// 当前速率下的变化时刻。
    pub fn eta(&self, input: u64, demand: u64) -> Eta {
        let (acc, out) = self.rates(input, demand);
        match acc.cmp(&out) {
            std::cmp::Ordering::Greater => {
                let gap = self.capacity() * MILLI - self.stored_milli;
                Eta::FullIn(gap.div_ceil(acc - out))
            }
            std::cmp::Ordering::Less => Eta::EmptyIn(self.stored_milli.div_ceil(out - acc)),
            std::cmp::Ordering::Equal => Eta::Steady,
        }
    }

    /// 推进 `dt_ms` 毫秒。满仓、空仓的切换精确到毫秒，所以分段推进与一次推进结果相同。
    pub fn step(&mut self, mut dt_ms: u64, input: u64, demand: u64) -> Flow {
        let mut total = Flow::default();
        while dt_ms > 0 {
            let (acc, out) = self.rates(input, demand);
            let seg = match self.eta(input, demand) {
                Eta::FullIn(t) | Eta::EmptyIn(t) => t.max(1).min(dt_ms),
                Eta::Steady => dt_ms,
            };
            let cap = self.capacity() as i128 * MILLI as i128;
            let mut accepted = acc as i128 * seg as i128;
            let mut delivered = out as i128 * seg as i128;
            let after = self.stored_milli as i128 + accepted - delivered;
            // 切换发生在这一段的最后一毫秒：多出的不收，不够的不送。
            if after > cap {
                accepted -= after - cap;
            } else if after < 0 {
                delivered += after;
            }
            let after = self.stored_milli as i128 + accepted - delivered;
            self.stored_milli = after as u64;
            total.accepted_in += accepted as u64;
            total.delivered_out += delivered as u64;
            self.record(seg, (accepted - delivered) as i64);
            dt_ms -= seg;
        }
        total
    }

    /// 把净流入按毫秒摊进 1 秒一格的窗口（面板读数，摊薄时的零头忽略）。
    fn record(&mut self, mut ms: u64, net: i64) {
        let per_ms = net / ms as i64;
        let all = ms;
        while ms > 0 {
            let take = (1000 - self.slot_ms as u64).min(ms);
            self.window[self.slot] += per_ms * take as i64;
            self.slot_ms += take as u32;
            ms -= take;
            if self.slot_ms == 1000 {
                self.slot = (self.slot + 1) % WINDOW_S;
                self.window[self.slot] = 0;
                self.slot_ms = 0;
            }
        }
        self.elapsed_ms += all;
    }

    /// 最近 60 秒的平均净流入，每秒毫单位；时间不足 60 秒时按已有时长平均。
    pub fn avg_net_per_s(&self) -> i64 {
        let span = self
            .elapsed_ms
            .min((WINDOW_S as u64 - 1) * 1000 + self.slot_ms as u64);
        if span == 0 {
            return 0;
        }
        self.window.iter().sum::<i64>() * 1000 / span as i64
    }
}
