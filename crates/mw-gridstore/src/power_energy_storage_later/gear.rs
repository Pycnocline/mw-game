//! 燃料电池、一次性电池、充电垫与出力优先级。

use super::{bare, FitError};
use crate::{Cell, Mu};

/// 每个发电口的燃料电池额定输出（单位/秒）。
pub const FUEL_CELL_PORT_UNITS: u64 = 270;
/// 一次性电池容量（单位）。
pub const DISPOSABLE_CAPACITY_UNITS: u64 = 600;

/// 燃料电池控制器：按发电口数和电解质单元估算输出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuelCell {
    shell: u8,
    ports: u32,
    stacks: [u32; 2],
}

impl FuelCell {
    /// 新建控制器，`shell_tier` 为所用外壳等级，`ports` 为发电口数。
    pub fn new(shell_tier: u8, ports: u32) -> Self {
        Self {
            shell: shell_tier,
            ports,
            stacks: [0; 2],
        }
    }
    /// 装入电解质单元（`fuel_cell_stack_t3` 要求外壳不低于 3，`_t4` 不低于 4）。
    pub fn install_stack(&mut self, id: &str) -> Result<(), FitError> {
        let (slot, need) = match bare(id) {
            "fuel_cell_stack_t3" => (0, 3),
            "fuel_cell_stack_t4" => (1, 4),
            _ => return Err(FitError::UnknownCell),
        };
        if self.shell < need {
            return Err(FitError::ShellTooLow { need });
        }
        self.stacks[slot] += 1;
        Ok(())
    }
    /// 额定输出上限（单位/秒）：每个发电口 270。
    pub fn max_output_units(&self) -> u64 {
        u64::from(self.ports) * FUEL_CELL_PORT_UNITS
    }
    /// 按个数加权的平均效率（千分比）；没有单元时为 0。
    pub fn efficiency_permille(&self) -> u64 {
        let n = u64::from(self.stacks[0] + self.stacks[1]);
        if n == 0 {
            return 0;
        }
        (500 * u64::from(self.stacks[0]) + 650 * u64::from(self.stacks[1])) / n
    }
    /// 给定每秒投入的化学能（单位/秒），返回电输出（单位/秒），不超过额定上限。
    pub fn output_units(&self, chemical_units: u64) -> u64 {
        (chemical_units.saturating_mul(self.efficiency_permille()) / 1000)
            .min(self.max_output_units())
    }
}

/// 一次性电池：只放不充。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisposableCell {
    remaining_mu: Mu,
}

impl DisposableCell {
    /// 新电池，满电。
    pub fn new() -> Self {
        Self {
            remaining_mu: DISPOSABLE_CAPACITY_UNITS * 1000,
        }
    }
    /// 剩余电量（毫单位）。
    pub fn remaining_mu(&self) -> Mu {
        self.remaining_mu
    }
    /// 取电，返回实际取出的毫单位。
    pub fn draw(&mut self, mu: Mu) -> Mu {
        let t = mu.min(self.remaining_mu);
        self.remaining_mu -= t;
        t
    }
    /// 充电始终被拒绝，返回 0。
    pub fn charge(&mut self, _mu: Mu) -> Mu {
        0
    }
}

impl Default for DisposableCell {
    fn default() -> Self {
        Self::new()
    }
}

/// 按登记 id 查充电垫额定功率（单位/秒）：`charge_pad_t1` 为 30，`charge_pad_t3` 为 270。
pub fn charge_pad_rated(id: &str) -> Option<u64> {
    match bare(id) {
        "charge_pad_t1" => Some(30),
        "charge_pad_t3" => Some(270),
        _ => None,
    }
}

/// 充电垫推进 `ms` 毫秒：总预算为 `rated * ms` 毫单位，按顺序给各电池补满，返回共充入的毫单位。
pub fn charge_pad_step(rated: u64, cells: &mut [Cell], ms: u64) -> Mu {
    let mut budget = rated.saturating_mul(ms);
    let mut total = 0;
    for c in cells {
        let room = (c.capacity_units * 1000).saturating_sub(c.stored_mu);
        let put = room.min(budget);
        c.stored_mu += put;
        budget -= put;
        total += put;
    }
    total
}

/// 电源类别，决定默认出力优先级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceClass {
    /// 光伏、风力、水力、地热。
    FreeRenewable,
    /// 储能放电。
    StorageDischarge,
    /// 燃料发电机、汽轮机、反应堆。
    Fuel,
}

/// 默认出力优先级：免费能源 1，储能放电 2，燃料 3（数字越小越先出力）。
pub fn default_priority(class: SourceClass) -> u8 {
    match class {
        SourceClass::FreeRenewable => 1,
        SourceClass::StorageDischarge => 2,
        SourceClass::Fuel => 3,
    }
}

/// 出力优先级调节器：给单个电源覆盖优先级。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PriorityController {
    overrides: Vec<(u32, u8)>,
}

impl PriorityController {
    /// 给编号为 `source` 的电源设置优先级，覆盖旧值。
    pub fn set(&mut self, source: u32, priority: u8) {
        self.overrides.retain(|(s, _)| *s != source);
        self.overrides.push((source, priority));
    }
    /// 取该电源的有效优先级。
    pub fn effective(&self, source: u32, class: SourceClass) -> u8 {
        self.overrides
            .iter()
            .find(|(s, _)| *s == source)
            .map_or_else(|| default_priority(class), |(_, p)| *p)
    }
    /// 按有效优先级升序排列电源编号，同级保持输入顺序。
    pub fn order(&self, sources: &[(u32, SourceClass)]) -> Vec<u32> {
        let mut v: Vec<(u8, usize, u32)> = sources
            .iter()
            .enumerate()
            .map(|(i, (id, c))| (self.effective(*id, *c), i, *id))
            .collect();
        v.sort();
        v.into_iter().map(|(_, _, id)| id).collect()
    }
}
