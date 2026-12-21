//! 温室控制器模块与农场管理器模块。

use super::YIELD_BONUS_POINTS;
use crate::bio_crop_crossing::{NUTRIENT_CAP, QUARTER_FERTILIZER_NUTRIENT};

/// 温室生长加速模块使阶段时长缩短的百分数。
pub const GROWTH_CUT_PERCENT: u32 = 25;

/// 温室控制器的三种模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GreenhouseModule {
    /// 生长加速：阶段时长 −25%，追加功率每秒 8，上限 2 个。
    Growth,
    /// 施肥：每槽每周期自动取肥补满养分，追加功率每秒 4，上限 1 个。
    Fert,
    /// 收获：每次收获额外 +20 产出加成，追加功率每秒 12，上限 1 个。
    Harvest,
}

impl GreenhouseModule {
    /// 物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Growth => "base:greenhouse_module_growth_t3",
            Self::Fert => "base:greenhouse_module_fert_t3",
            Self::Harvest => "base:greenhouse_module_harvest_t4",
        }
    }
    /// 追加功率，每秒点数。
    pub fn power_w(self) -> u32 {
        match self {
            Self::Growth => 8,
            Self::Fert => 4,
            Self::Harvest => 12,
        }
    }
    /// 同种模块的装入上限。
    pub fn max_count(self) -> u8 {
        if self == Self::Growth {
            2
        } else {
            1
        }
    }
}

/// 一组温室模块的追加功率；每种按上限截断数量。
pub fn greenhouse_extra_power_w(growth: u8, fert: u8, harvest: u8) -> u32 {
    let n = |m: GreenhouseModule, k: u8| u32::from(k.min(m.max_count())) * m.power_w();
    n(GreenhouseModule::Growth, growth)
        + n(GreenhouseModule::Fert, fert)
        + n(GreenhouseModule::Harvest, harvest)
}

/// 阶段时长的节奏百分数，可直接作为 `stage_ms` 的 `pacing_percent`：每个生长模块 −25%（暂按相加），至多 2 个。
pub fn growth_pacing_percent(growth_modules: u8) -> u32 {
    100 - GROWTH_CUT_PERCENT * u32::from(growth_modules.min(2))
}

/// 施肥模块给一个槽补肥：养分不足 100 时补满，用掉的 1/4 份肥料不超过库存。
/// 返回（补后养分，用掉的 1/4 份数）。
pub fn fert_top_up(nutrient: u32, stock_quarters: u32) -> (u32, u32) {
    let need = NUTRIENT_CAP
        .saturating_sub(nutrient)
        .div_ceil(QUARTER_FERTILIZER_NUTRIENT);
    let used = need.min(stock_quarters);
    (
        (nutrient + used * QUARTER_FERTILIZER_NUTRIENT).min(NUTRIENT_CAP),
        used,
    )
}

/// 收获模块下的产出百分数：基础为 `yield_percent(fruit)`，装了加 20 个百分点。
pub fn harvest_yield_percent(fruit: u8, has_harvest_module: bool) -> u32 {
    crate::yield_percent(fruit)
        + if has_harvest_module {
            YIELD_BONUS_POINTS
        } else {
            0
        }
}

/// 农场管理器的两种模块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmModule {
    /// 作物模块：管理作物，多个模块可处理不同作物区。
    Crop,
    /// 林木模块：种植并收获树木，树苗按基因位择优。
    Tree,
}

impl FarmModule {
    /// 物品标识。
    pub fn id(self) -> &'static str {
        match self {
            Self::Crop => "base:farm_module_crop_t2",
            Self::Tree => "base:farm_module_tree_t2",
        }
    }
    /// 是否管理树木。
    pub fn manages_trees(self) -> bool {
        self == Self::Tree
    }
}
