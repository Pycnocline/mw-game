//! 终局组件二组：原初部件、区域取芯钻与区域样本的规则（#631）。
//!
//! 原初部件是各终局设备“最后一级”的门槛：本模块给出每件的微粒与星痕结晶耗量，
//! 并把“储能塔第 8 层需要原初稳定芯”接到 [`Tower`]；区域样本的等级接到解析炉的
//! [`SampleKind`]。全部整数运算。物品 id 与数据在分片 `endgame-cls-component-2`。

use crate::resolver::{SampleKind, Yield};
use crate::vault_tower::{LayerError, Tower, MAX_LAYERS};
use crate::Key;

/// 每件原初部件另耗的星际微粒份数（占位项提议 C）。
pub const PARTICLES_PER_PRIMAL_CORE: u64 = 4;
/// 原初稳定芯与原初汇聚芯各另耗的星痕结晶枚数（提议）。
pub const CRYSTALS_PER_MARK_CORE: u64 = 2;
/// 区域样本与取芯钻的最高等级。
pub const MAX_SAMPLE_TIER: u8 = 7;

/// 四种原初部件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimalCore {
    /// 原初环芯：解析炉三级环与恒星熔炉第三环。
    Ring,
    /// 原初稳定芯：储能塔第 8 层与稳定器。
    Stabilizer,
    /// 原初汇聚芯：汇聚阵列。
    Converge,
    /// 原初单元芯：收集阵列第 n 个以后的单元。
    Cell,
}

impl PrimalCore {
    /// 四种部件，顺序与登记册一致。
    pub const ALL: [PrimalCore; 4] = [
        PrimalCore::Ring,
        PrimalCore::Stabilizer,
        PrimalCore::Converge,
        PrimalCore::Cell,
    ];

    /// 登记 id。
    pub fn item_id(self) -> &'static str {
        match self {
            PrimalCore::Ring => "base:primal_ring_core",
            PrimalCore::Stabilizer => "base:primal_stabilizer_core",
            PrimalCore::Converge => "base:primal_converge_core",
            PrimalCore::Cell => "base:primal_cell_core",
        }
    }

    /// 制作时另耗的微粒份数。
    pub fn particles(self) -> u64 {
        PARTICLES_PER_PRIMAL_CORE
    }

    /// 制作时另耗的星痕结晶枚数：只有稳定芯与汇聚芯耗。
    pub fn crystals(self) -> u64 {
        match self {
            PrimalCore::Stabilizer | PrimalCore::Converge => CRYSTALS_PER_MARK_CORE,
            _ => 0,
        }
    }
}

/// 三类环或恒星熔炉的环，到第 3 级时需要原初环芯。
pub fn ring_needs_core(level: u8) -> bool {
    level == 3
}

/// 收集阵列的第 `index` 个单元（从 1 数）是否需要原初单元芯：超过阈值 `from_n` 之后才要。
pub fn cell_needs_core(index: u32, from_n: u32) -> bool {
    index > from_n
}

/// 储能塔加层失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddLayerError {
    /// 第 8 层需要原初稳定芯。
    NeedStabilizerCore,
    /// 塔自身拒绝，如已到最高层。
    Tower(LayerError),
}

/// 给塔加一层。加到第 8 层要求 `has_core` 为真，调用方在成功后扣除那一件稳定芯；失败时塔不变。
pub fn add_layer(tower: &mut Tower, has_core: bool) -> Result<(), AddLayerError> {
    let next = tower.layers() + 1;
    if next == MAX_LAYERS && !has_core {
        return Err(AddLayerError::NeedStabilizerCore);
    }
    tower.add_layer().map_err(AddLayerError::Tower)
}

/// 取芯钻能否取某等级的样本：钻头等级不低于样本等级，且都在 1 到 7（对应关系的解释见 README）。
pub fn drill_can_take(drill_tier: u8, sample_tier: u8) -> bool {
    (1..=MAX_SAMPLE_TIER).contains(&drill_tier)
        && (1..=MAX_SAMPLE_TIER).contains(&sample_tier)
        && sample_tier <= drill_tier
}

/// 区域样本的登记 id，等级超出 1 到 7 时返回 `None`。
pub fn sample_item_id(tier: u8) -> Option<String> {
    (1..=MAX_SAMPLE_TIER)
        .contains(&tier)
        .then(|| format!("base:region_sample_t{tier}"))
}

/// 取芯钻的登记 id，等级超出 1 到 7 时返回 `None`。
pub fn drill_item_id(tier: u8) -> Option<String> {
    (1..=MAX_SAMPLE_TIER)
        .contains(&tier)
        .then(|| format!("base:core_drill_t{tier}"))
}

/// 由样本等级与区域产出表构造解析炉的样本种类，样本等级即解析炉要求的结构等级。
pub fn sample_kind(tier: u8, item: Key, yields: Vec<Yield>) -> Option<SampleKind> {
    (1..=MAX_SAMPLE_TIER).contains(&tier).then_some(SampleKind {
        item,
        level: tier,
        yields,
    })
}
