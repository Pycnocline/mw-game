//! 洁净车间控制器的暂定配方（待平衡、待设计）。
//!
//! 单方块近似：控制器放下即开工，没有洁净度升降、滤芯与门，开工良率取表里中间一档。
//! 每档控制器只切割并制作与自己对应的一代：三档做第二代，四档做第三代，依此类推。
//! 切片以硅棒为料，一片出 [`CHIPS_PER_WAFER`] 颗芯片；碎片返还与良率锁定尚未建模。
//! 数值集中在本文件，编号前缀与其他暂定配方相同。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};

/// 一片晶圆出的芯片数：说明列给出 99 以上 8 颗、95 以上 7 颗、90 以上 6 颗，取中间档。
pub const CHIPS_PER_WAFER: u32 = 7;
/// 切片工时，单位毫秒。
pub const WAFER_MS: u64 = 6000;
/// 制芯片工时，单位毫秒。
pub const CHIP_MS: u64 = 8000;
/// 控制器最低档与最高档。
pub const TIERS: std::ops::RangeInclusive<u8> = 3..=6;

/// 第 `tier` 档控制器的工位名，与方块名相同（展示世界按工位名找设备）。
pub fn station(tier: u8) -> String {
    format!("cleanroom_controller_t{tier}")
}

/// 第 `tier` 档控制器做的晶圆与芯片代数：三档对应第二代。
pub fn generation(tier: u8) -> u8 {
    tier - 1
}

/// 全部洁净车间配方：每档一条切片、一条制芯片。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn cleanroom_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    for tier in TIERS {
        let g = generation(tier);
        let (wafer, chip) = (format!("wafer_g{g}"), format!("chip_g{g}"));
        // 能耗为每 50 毫秒一份乘档位，保证功率为整数。
        let energy = |ms: u64| ms / STEP_MS * u64::from(tier);
        let rows = [
            ("rod_silicon", 1, wafer.as_str(), 1, WAFER_MS),
            (wafer.as_str(), 1, chip.as_str(), CHIPS_PER_WAFER, CHIP_MS),
        ];
        for (input, n, output, m, ms) in rows {
            if !exists(input) || !exists(output) {
                continue;
            }
            out.push(
                json!({"id": format!("{PROVISIONAL_PREFIX}{output}_t{tier}"),
                "station": station(tier),
                "output": {"item": output, "count": m},
                "inputs": [{"item": input, "count": n}],
                "time_ms": ms, "energy": energy(ms)}),
            );
        }
    }
    out
}
