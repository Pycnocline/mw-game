//! 储能后期内容规则：半档阵列单元与空白单元、外壳等级、燃料电池、一次性电池、充电垫、出力优先级。
//!
//! 纯整数逻辑，不读世界也不读时钟；时间只以毫秒步长传入。
//! 1 单位 = 1000 毫单位，单位/秒乘以毫秒数恰好得到毫单位，因此不丢余量。

use crate::Mu;

mod gear;

pub use gear::*;

pub(crate) fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

/// 按 `structure_shell_t<级>` 解析本组外壳等级，只接受 0、1、2、4、6。
pub fn parse_shell_id(id: &str) -> Option<u8> {
    let t: u8 = bare(id).strip_prefix("structure_shell_t")?.parse().ok()?;
    matches!(t, 0 | 1 | 2 | 4 | 6).then_some(t)
}

/// 本组阵列单元种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// 空白单元：容量 0、无自放电，只占位。
    Blank,
    /// 一代半储能单元。
    HalfT4,
    /// 二代半储能单元。
    HalfT6,
}

impl CellKind {
    /// 按登记 id 查单元种类。
    pub fn from_id(id: &str) -> Option<Self> {
        match bare(id) {
            "array_cell_blank" => Some(Self::Blank),
            "array_cell_t4" => Some(Self::HalfT4),
            "array_cell_t6" => Some(Self::HalfT6),
            _ => None,
        }
    }
    /// 最低外壳等级（空白单元取其档位下限 3）。
    pub fn min_shell(self) -> u8 {
        match self {
            Self::Blank => 3,
            Self::HalfT4 => 4,
            Self::HalfT6 => 6,
        }
    }
    /// 容量（单位）。
    pub fn capacity_units(self) -> u64 {
        match self {
            Self::Blank => 0,
            Self::HalfT4 => 6_000_000,
            Self::HalfT6 => 60_000_000,
        }
    }
    /// 自放电（单位/秒）。
    pub fn leak_units_per_s(self) -> u64 {
        match self {
            Self::Blank => 0,
            Self::HalfT4 => 3,
            Self::HalfT6 => 10,
        }
    }
    fn slot(self) -> usize {
        self as usize
    }
}

/// 装入单元失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitError {
    /// 登记 id 不是本组单元。
    UnknownCell,
    /// 外壳等级不足，需要的最低等级。
    ShellTooLow {
        /// 需要的最低外壳等级。
        need: u8,
    },
    /// 没有可替换的空白单元。
    NoBlank,
}

/// 带空白占位的储能阵列：所有单元共用一个能量池。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotArray {
    shell: u8,
    counts: [u32; 3],
    stored_mu: Mu,
}

impl SlotArray {
    /// 用外壳等级新建空阵列。
    pub fn new(shell_tier: u8) -> Self {
        Self {
            shell: shell_tier.min(7),
            counts: [0; 3],
            stored_mu: 0,
        }
    }
    /// 按登记 id 装入一个单元。
    pub fn install(&mut self, id: &str) -> Result<(), FitError> {
        let kind = CellKind::from_id(id).ok_or(FitError::UnknownCell)?;
        if kind.min_shell() > self.shell {
            return Err(FitError::ShellTooLow {
                need: kind.min_shell(),
            });
        }
        self.counts[kind.slot()] += 1;
        Ok(())
    }
    /// 把一个空白单元换成真单元；存量保留。
    pub fn replace_blank(&mut self, id: &str) -> Result<(), FitError> {
        let kind = CellKind::from_id(id).ok_or(FitError::UnknownCell)?;
        if kind.min_shell() > self.shell {
            return Err(FitError::ShellTooLow {
                need: kind.min_shell(),
            });
        }
        let blank = CellKind::Blank.slot();
        if self.counts[blank] == 0 {
            return Err(FitError::NoBlank);
        }
        self.counts[blank] -= 1;
        self.counts[kind.slot()] += 1;
        Ok(())
    }
    /// 某种单元已装个数。
    pub fn count(&self, kind: CellKind) -> u32 {
        self.counts[kind.slot()]
    }
    /// 总容量（单位）。
    pub fn capacity_units(&self) -> u64 {
        self.sum(CellKind::capacity_units)
    }
    /// 总自放电（单位/秒）。
    pub fn leak_units_per_s(&self) -> u64 {
        self.sum(CellKind::leak_units_per_s)
    }
    fn sum(&self, f: fn(CellKind) -> u64) -> u64 {
        [CellKind::Blank, CellKind::HalfT4, CellKind::HalfT6]
            .iter()
            .map(|k| f(*k) * u64::from(self.counts[k.slot()]))
            .sum()
    }
    /// 当前存量（毫单位）。
    pub fn stored_mu(&self) -> Mu {
        self.stored_mu
    }
    /// 设置存量，不超过容量。
    pub fn set_stored_mu(&mut self, mu: Mu) {
        self.stored_mu = mu.min(self.capacity_units() * 1000);
    }
    /// 推进 `ms` 毫秒自放电；有存量才扣，以存量为限，返回实际扣除的毫单位。
    pub fn tick_leak(&mut self, ms: u64) -> Mu {
        let want = self.leak_units_per_s().saturating_mul(ms);
        let took = want.min(self.stored_mu);
        self.stored_mu -= took;
        took
    }
}
