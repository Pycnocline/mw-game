//! 首级光伏板的暂定配方（待平衡）：光伏从信息时代起，切片由硅晶锭切出，面板用铝。
//!
//! 更高级的面板在 [`super::shell_recipes`] 里由低一级面板合成，所以整条线都随硅晶锭后移。
//! 编号带 `shardm_solar_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 切片用的工位。
const CUTTER: &str = "lathe_t1";
/// 每根硅晶锭切出的片数。
const SLICES: u32 = 6;
/// 切一根的工时，毫秒。
const CUT_MS: u64 = 6000;

/// 切片与首级面板两条配方。`exists` 判断物品键是否已登记，缺任何一样就整组跳过。
pub fn solar_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    const NEEDED: [&str; 6] = [
        "boule_silicon",
        "solar_crystal_slice",
        "ingot_aluminum",
        "plate_aluminum",
        "cable",
        "solar_panel_t1",
    ];
    let Some(cutter) = station_balance(CUTTER) else {
        return Vec::new();
    };
    if !NEEDED.iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}solar_slice"), "station": CUTTER,
            "output": {"item": "solar_crystal_slice", "count": SLICES},
            "inputs": [{"item": "boule_silicon", "count": 1}],
            "time_ms": CUT_MS, "energy": energy_for(cutter, CUT_MS)}),
        json!({"id": format!("{PROVISIONAL_PREFIX}solar_panel_t1"), "station": "workbench",
            "shape": ["SSS", "ICI", "PPP"],
            "key": {"S": "solar_crystal_slice", "I": "ingot_aluminum", "C": "cable", "P": "plate_aluminum"},
            "output": {"item": "solar_panel_t1", "count": 1}}),
    ]
}
