//! 用成品芯片装控制板的暂定配方：五到七档各一条，一枚芯片、一张板、两根线出两块，
//! 比不用芯片的配方省一半金属和四分之三的线。不用芯片的配方保留，没有封装厂也能升档。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};
use super::component_recipes::{METALS, PIECE_MS};

/// 控制板档位减去芯片代数。
const TIER_ABOVE_GENERATION: usize = 3;

/// 芯片控制板配方。要排在不用芯片的配方前面：装配机默认取第一条开得了工的，放了芯片就该用上。
pub fn chip_board_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    (5..=7usize)
        .filter_map(|tier| {
            let chip = format!("ic_g{}", tier - TIER_ABOVE_GENERATION);
            let board = format!("control_board_t{tier}");
            let [plate, ..] = METALS[tier - 1];
            let known = [chip.as_str(), &board, plate, "wire"]
                .iter()
                .all(|k| exists(k));
            known.then(|| {
                json!({
                    "id": format!("{PROVISIONAL_PREFIX}chip_{board}"),
                    "station": "assembler",
                    "output": {"item": board, "count": 2},
                    "inputs": [
                        {"item": chip, "count": 1},
                        {"item": plate, "count": 1},
                        {"item": "wire", "count": 2},
                    ],
                    "time_ms": PIECE_MS,
                    "energy": PIECE_MS / STEP_MS,
                })
            })
        })
        .collect()
}
