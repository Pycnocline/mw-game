//! 生质祭坛组：核心档位声明、符文配置校验、灌注消耗与导流速度、储质宝珠与区域装置解锁。
//! 数值只取登记册说明列；暂定与提议的项在分片里标 `provisional`。纯整数，不读时钟。

use crate::{reactor_ml, rune_slots, AltarTier, RiteError};

/// 一种祭坛核心的登记册声明。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreDecl {
    /// 登记册标识。
    pub id: &'static str,
    /// 核心档位。
    pub tier: AltarTier,
    /// 符文位数。
    pub slots: u32,
    /// 无符文时的储量（毫升）。
    pub base_cap_ml: u32,
    /// 无符文时的灌注速度（毫升每秒）。
    pub base_speed_per_s: u32,
}

/// 三级核心，按档位升序；一级无符文位。
pub const CORES: [CoreDecl; 3] = [
    CoreDecl {
        id: "base:life_altar_core_t1",
        tier: AltarTier::T1,
        slots: 0,
        base_cap_ml: 10_000,
        base_speed_per_s: 20,
    },
    CoreDecl {
        id: "base:life_altar_core_t2",
        tier: AltarTier::T2,
        slots: 8,
        base_cap_ml: 10_000,
        base_speed_per_s: 20,
    },
    CoreDecl {
        id: "base:life_altar_core_t3",
        tier: AltarTier::T3,
        slots: 12,
        base_cap_ml: 10_000,
        base_speed_per_s: 20,
    },
];

/// 效率、导流符文的生效枚数上限（提议）。
pub const MAX_EFFECTIVE_RUNES: u32 = 4;
/// 每枚效率符文降低的灌注消耗百分点（提议）。
pub const EFFICIENCY_PCT_PER_RUNE: u32 = 5;
/// 每枚导流符文提高的转入速度百分点（提议）。
pub const FLOW_PCT_PER_RUNE: u32 = 25;

/// 储质宝珠 1 至 3 级的账户上限（毫升）；三级为提议值。
pub const ORBS: [(&str, u8, u32); 3] = [
    ("base:life_orb_t1", 1, 5_000),
    ("base:life_orb_t2", 2, 25_000),
    ("base:life_orb_t3", 3, 125_000),
];

/// 研究项“区域装置”解锁的装置标识。
pub const AREA_UNLOCKS: [&str; 4] = [
    "base:area_harvester",
    "base:area_collector",
    "base:area_lighter",
    "base:area_irrigator",
];

/// 一个核心上的符文配置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loadout {
    /// 容量符文枚数。
    pub capacity: u32,
    /// 速度符文枚数。
    pub speed: u32,
    /// 效率符文枚数（仅三级）。
    pub efficiency: u32,
    /// 导流符文枚数（仅三级）。
    pub flow: u32,
}

/// 校验符文配置：总数不超过符文位，容量、速度符文需二级以上，效率、导流符文需三级。
pub fn check_loadout(tier: AltarTier, l: &Loadout) -> Result<(), RiteError> {
    if l.efficiency + l.flow > 0 && tier != AltarTier::T3 {
        return Err(RiteError::TierTooLow("效率与导流符文需要三级核心".into()));
    }
    let total = [l.capacity, l.speed, l.efficiency, l.flow]
        .iter()
        .fold(0u32, |s, n| s.saturating_add(*n));
    if total > rune_slots(tier) {
        return Err(RiteError::Full("符文槽已满".into()));
    }
    Ok(())
}

/// 灌注配方的生质消耗：每枚效率符文 −5%，至多 4 枚生效，结果向上取整（提议）。
pub fn infusion_cost_ml(base_ml: u32, efficiency_runes: u32) -> u32 {
    let n = efficiency_runes.min(MAX_EFFECTIVE_RUNES);
    let keep = 100 - EFFICIENCY_PCT_PER_RUNE * n;
    (u64::from(base_ml) * u64::from(keep)).div_ceil(100) as u32
}

/// 宝珠向账户转入的速度：每枚导流符文 +25%，至多 4 枚生效，向下取整（提议）。
pub fn orb_flow_per_s(base_per_s: u32, flow_runes: u32) -> u32 {
    let n = flow_runes.min(MAX_EFFECTIVE_RUNES);
    (u64::from(base_per_s) * u64::from(100 + FLOW_PCT_PER_RUNE * n) / 100) as u32
}

/// 有机废料份数换得的生质毫升数，每份 20 毫升。
pub fn convert_waste_ml(units: u32) -> u32 {
    reactor_ml(units)
}
