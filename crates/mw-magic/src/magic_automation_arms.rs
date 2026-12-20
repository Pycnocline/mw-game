//! 注谐自动化：高密度谐罐、注谐机械臂（1 到 3 级）、布局预设卡与注谐样板。
//!
//! 数值只取登记册说明列：谐罐容量 1,024、出料每秒 2；机械臂每放一件 500 毫秒、
//! 每秒 5 能。全部整数，只看传入的游戏毫秒数，拆成多次推进结果一致。
//! 没给的数值（1 级机械臂的底座数等）不在这里编造。

use crate::essence::Spectrum;
use crate::infusion::{stability, Infusion, Stability, MAX_SIDE};

/// 高密度谐罐容量（谐）。
pub const DENSE_TANK_CAP: u32 = 1_024;
/// 高密度谐罐出料上限（谐每秒）。
pub const DENSE_TANK_OUT_PER_S: u32 = 2;
/// 机械臂每放一件所需的游戏毫秒。
pub const ARM_PLACE_MS: u32 = 500;
/// 机械臂工作时的功率（能每秒）。
pub const ARM_POWER_PER_S: u32 = 5;
/// 2 级及以上机械臂支持的底座数。
pub const ARM_T2_PEDESTALS: usize = 8;

/// 高密度谐罐：只作储备，容量有限，出料限速。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DenseTank {
    stored: u32,
    carry_milli: u32,
}

impl DenseTank {
    /// 空罐。
    pub fn new() -> DenseTank {
        DenseTank::default()
    }

    /// 当前储量（谐）。
    pub fn stored(&self) -> u32 {
        self.stored
    }

    /// 存入最多 `amount` 谐，返回实际存入量；超出容量的部分不收。
    pub fn fill(&mut self, amount: u32) -> u32 {
        let take = amount.min(DENSE_TANK_CAP - self.stored);
        self.stored += take;
        take
    }

    /// 经过 `elapsed_ms` 毫秒，想取最多 `want` 谐，返回实际取出量。
    /// 出料额度按每秒 2 谐累计，不足 1 谐的零头留到下次；罐空时零头清零。
    pub fn drain(&mut self, elapsed_ms: u32, want: u32) -> u32 {
        let budget = self.carry_milli + elapsed_ms * DENSE_TANK_OUT_PER_S;
        let give = (budget / 1000).min(want).min(self.stored);
        self.stored -= give;
        self.carry_milli = if self.stored == 0 {
            0
        } else {
            (budget - give * 1000).min(999)
        };
        give
    }
}

/// 机械臂档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArmTier {
    /// 1 级。
    T1,
    /// 2 级：8 副底座与布局预设。
    T2,
    /// 3 级：在 2 级之上接存储网络供料。
    T3,
}

impl ArmTier {
    /// 登记册 id。
    pub fn id(self) -> &'static str {
        match self {
            ArmTier::T1 => "base:infusion_arm_t1",
            ArmTier::T2 => "base:infusion_arm_t2",
            ArmTier::T3 => "base:infusion_arm_t3",
        }
    }

    /// 是否支持布局预设卡。
    pub fn supports_layout_card(self) -> bool {
        self >= ArmTier::T2
    }

    /// 是否可从存储网络供料。
    pub fn network_supply(self) -> bool {
        self >= ArmTier::T3
    }

    /// 底座数上限；1 级说明列没给，返回 `None`。
    pub fn pedestal_limit(self) -> Option<usize> {
        (self >= ArmTier::T2).then_some(ARM_T2_PEDESTALS)
    }
}

/// 摆放作业的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArmError {
    /// 布局用到的底座超出该档位上限。
    TooManyPedestals,
    /// 该档位不支持布局预设卡。
    NoLayoutCard,
}

/// 一次摆放作业：按底座序号从小到大逐件摆放。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmJob {
    queue: Vec<(usize, String)>,
    placed: usize,
    acc_ms: u32,
    busy_ms: u64,
}

impl ArmJob {
    /// 为给定布局开工；`side[i]` 是底座 i + 1 要放的物品键，空表示不放。
    pub fn start(tier: ArmTier, side: &[Option<&str>; MAX_SIDE]) -> Result<ArmJob, ArmError> {
        let queue: Vec<(usize, String)> = side
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|k| (i + 1, k.to_owned())))
            .collect();
        if let Some(limit) = tier.pedestal_limit() {
            if queue.iter().any(|(n, _)| *n > limit) {
                return Err(ArmError::TooManyPedestals);
            }
        }
        Ok(ArmJob {
            queue,
            placed: 0,
            acc_ms: 0,
            busy_ms: 0,
        })
    }

    /// 经过 `dt_ms` 毫秒，返回这段时间新放下的 `(底座序号, 物品键)`。
    /// 全部放完后不再计工作时间。
    pub fn advance(&mut self, dt_ms: u32) -> Vec<(usize, String)> {
        let mut out = Vec::new();
        let mut left = dt_ms;
        while left > 0 && self.placed < self.queue.len() {
            let need = ARM_PLACE_MS - self.acc_ms;
            let step = left.min(need);
            self.acc_ms += step;
            self.busy_ms += u64::from(step);
            left -= step;
            if self.acc_ms == ARM_PLACE_MS {
                out.push(self.queue[self.placed].clone());
                self.placed += 1;
                self.acc_ms = 0;
            }
        }
        out
    }

    /// 是否全部放完。
    pub fn done(&self) -> bool {
        self.placed == self.queue.len()
    }

    /// 累计耗能，单位为毫能（1 能 = 1,000 毫能）：工作毫秒 × 每秒 5 能。
    pub fn energy_milli(&self) -> u64 {
        self.busy_ms * u64::from(ARM_POWER_PER_S)
    }
}

/// 布局预设卡：记录配方自带的底座布局与所需稳定度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutCard {
    /// 底座 1 到 8 的物品键。
    pub side: [Option<String>; MAX_SIDE],
    /// 配方要求的稳定度。
    pub required: i32,
}

impl LayoutCard {
    /// 按卡上布局算稳定度。
    pub fn stability(&self) -> Stability {
        let side: [Option<&str>; MAX_SIDE] = std::array::from_fn(|i| self.side[i].as_deref());
        stability(&side, self.required)
    }

    /// 用卡开工；档位不支持预设卡时拒绝。
    pub fn start(&self, tier: ArmTier) -> Result<ArmJob, ArmError> {
        if !tier.supports_layout_card() {
            return Err(ArmError::NoLayoutCard);
        }
        let side: [Option<&str>; MAX_SIDE] = std::array::from_fn(|i| self.side[i].as_deref());
        ArmJob::start(tier, &side)
    }
}

/// 注谐样板：一个注谐配方的布局与谐质清单（提议），供存储网络对产物下单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InfusionPattern {
    /// 布局预设。
    pub layout: LayoutCard,
    /// 所需谐质清单。
    pub need: Spectrum,
}

impl InfusionPattern {
    /// 对照网络库存，算还缺哪些谐质；不改库存。
    pub fn shortfall(&self, stock: &Spectrum) -> Spectrum {
        let mut copy = *stock;
        let mut job = Infusion::new(self.need);
        job.pull(&mut copy);
        job.missing()
    }
}
