//! 输电后期内容规则：线缆支架、分线盒、线路开关、单向阀、线缆钳、创造电源。
//!
//! 纯整数逻辑，不读世界也不读时钟。线缆容量沿用 [`crate::cable_capacity`]。

use crate::{cable_capacity, Units};

/// 线缆支架不改变电气参数：返回传入的容量。
pub fn support_capacity(cable_units: Units) -> Units {
    cable_units
}

/// 分线盒容量：一格内并排多根同种线，容量按根数相加。
/// 线缆级别必须相同且不超过 7，根数至少 1，否则返回 `None`。
pub fn junction_capacity(tiers: &[u8]) -> Option<Units> {
    let first = *tiers.first()?;
    if first > 7 || tiers.iter().any(|t| *t != first) {
        return None;
    }
    Some(cable_capacity(first) * tiers.len() as u64)
}

/// 线路开关：手动或控制信号断开、接通一段线路；不是过载保护，过载时不会自动跳开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridSwitch {
    closed: bool,
}

impl GridSwitch {
    /// 新开关，初始接通。
    pub fn new() -> Self {
        Self { closed: true }
    }
    /// 手动切换。
    pub fn set_closed(&mut self, closed: bool) {
        self.closed = closed;
    }
    /// 由控制信号驱动：有信号则断开，无信号则接通。
    pub fn apply_signal(&mut self, signal_on: bool) {
        self.closed = !signal_on;
    }
    /// 当前是否接通。
    pub fn is_closed(&self) -> bool {
        self.closed
    }
    /// 通过的功率：接通时按线缆容量放行请求，断开时为 0。过载只截断，不改变开关状态。
    pub fn pass(&self, request: Units, cable_units: Units) -> Units {
        if self.closed {
            request.min(cable_units)
        } else {
            0
        }
    }
}

impl Default for GridSwitch {
    fn default() -> Self {
        Self::new()
    }
}

/// 单向阀的流向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// 与阀的箭头同向。
    Forward,
    /// 与阀的箭头反向。
    Reverse,
}

/// 单向阀：只允许能量沿正向通过，容量按所连线缆。
pub fn diode_pass(request: Units, cable_units: Units, dir: Flow) -> Units {
    match dir {
        Flow::Forward => request.min(cable_units),
        Flow::Reverse => 0,
    }
}

/// 线缆钳切分：长度为 `len` 格的一段线在第 `at` 格之后切开（1 至 len-1），
/// 返回前后两段的格数；切不开返回 `None`。
pub fn cut_segment(len: usize, at: usize) -> Option<(usize, usize)> {
    (at >= 1 && at < len).then(|| (at, len - at))
}

/// 创造电源：仅创造模式，不可合成，能级与输出可调。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreativeSource {
    tier: u8,
    output: Units,
}

impl CreativeSource {
    /// 新建，能级超过 7 取 7。
    pub fn new(tier: u8, output: Units) -> Self {
        Self {
            tier: tier.min(7),
            output,
        }
    }
    /// 调整能级（0 至 7）。
    pub fn set_tier(&mut self, tier: u8) {
        self.tier = tier.min(7);
    }
    /// 调整输出（单位/秒）。
    pub fn set_output(&mut self, output: Units) {
        self.output = output;
    }
    /// 当前能级。
    pub fn tier(&self) -> u8 {
        self.tier
    }
    /// 当前输出；生存模式下为 0。
    pub fn output(&self, creative_mode: bool) -> Units {
        if creative_mode {
            self.output
        } else {
            0
        }
    }
}

/// 创造电源不可合成，不进入生存配方。
pub fn creative_source_craftable() -> bool {
    false
}
