//! 发电类：气体与半流体发电机、四五级光伏板、日照锅炉、过热蒸汽与助燃口。

use crate::types::Power;

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

/// 燃料发电机规格：输出上限与效率（千分比，未给出时为 `None`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenSpec {
    /// 输出上限（单位/秒）。
    pub cap: Power,
    /// 效率千分比；说明列没给的为 `None`。
    pub eff_permille: Option<u64>,
}

impl GenSpec {
    /// 给定每秒输入热量（单位/秒），返回输出（单位/秒），受上限约束；效率未给出时返回 `None`。
    pub fn output(&self, heat_units_s: u64) -> Option<Power> {
        let eff = self.eff_permille?;
        Some((heat_units_s.saturating_mul(eff) / 1000).min(self.cap))
    }
}

/// 按登记 id 查发电机规格：`gas_generator_t2` 上限 90；`semifluid_generator_t1` 上限 30、效率 55%。
pub fn generator_spec(id: &str) -> Option<GenSpec> {
    match bare(id) {
        "gas_generator_t2" => Some(GenSpec {
            cap: 90,
            eff_permille: None,
        }),
        "semifluid_generator_t1" => Some(GenSpec {
            cap: 30,
            eff_permille: Some(550),
        }),
        _ => None,
    }
}

/// 四、五级光伏板峰值（单位/秒）：384、1,536；每级为低一级的 4 倍。
pub fn solar_peak_later(id: &str) -> Option<Power> {
    match bare(id) {
        "solar_panel_t4" => Some(384),
        "solar_panel_t5" => Some(1_536),
        _ => None,
    }
}

/// 光伏板上方有遮挡方块时不出力；光伏支架保证上方无遮挡。
pub fn solar_exposed(blocks_above: u32) -> bool {
    blocks_above == 0
}

/// 日照锅炉：白天产汽、夜里为 0、不烧燃料；水垢积累后产汽下降，除垢后恢复。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SolarBoiler {
    scale: u32,
}

impl SolarBoiler {
    /// 新锅炉，无水垢。
    pub fn new() -> Self {
        Self::default()
    }
    /// 水垢积累 `n` 级。
    pub fn add_scale(&mut self, n: u32) {
        self.scale = self.scale.saturating_add(n);
    }
    /// 除垢刷刮除全部水垢。
    pub fn descale(&mut self) {
        self.scale = 0;
    }
    /// 当前水垢级数。
    pub fn scale(&self) -> u32 {
        self.scale
    }
    /// 一段时间内的产汽毫升：`rate_ml_s` 为满效率产汽量（待定），`daytime_ms` 为其间白天时长，
    /// `factor_permille` 为当前水垢级数对应的保持比例（待定表，由调用方给出）。
    pub fn output_ml(&self, rate_ml_s: u64, daytime_ms: u64, factor_permille: u64) -> u64 {
        let full = u128::from(rate_ml_s) * u128::from(daytime_ms) / 1000;
        (full * u128::from(factor_permille.min(1000)) / 1000) as u64
    }
}

/// 过热蒸汽每毫升顶多少毫升普通蒸汽。
pub const SUPERHEATED_RATIO: u64 = 2;

/// 过热蒸汽折合的普通蒸汽毫升数，汽轮机可直接使用。
pub fn normal_steam_equivalent_ml(superheated_ml: u64) -> u64 {
    superheated_ml.saturating_mul(SUPERHEATED_RATIO)
}

/// 助燃口：注入氧气后输出多 50%（向下取整）；没有氧气时输出不变。
pub fn oxidizer_output(base_output: Power, oxygen_supplied: bool) -> Power {
    if oxygen_supplied {
        base_output.saturating_add(base_output / 2)
    } else {
        base_output
    }
}
