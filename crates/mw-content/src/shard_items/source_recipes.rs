//! 原料来源的暂定机器配方（待平衡、待设计）：让每种冶炼与压缩原料都能从世界里拿到。
//!
//! - 锡、锌、镍矿石直接出锭；
//! - 世界里没有铅矿和金矿方块，铅取自炉渣、金取自尾砂（伴生与痕量，损耗大）；
//! - 铬、银、铂也没有矿方块：铬取自炉渣、银取自铅锭（脱银）、铂取自镍锭（阳极泥），都走离心分离；
//! - 煤、硫、石英、树脂藤经压碎机出粉；石英另可熔成晶锭，树脂粉可压成管料和板料。
//!
//! 编号带 `shardm_source_` 前缀。赤晶由开采赤晶簇直接掉落（见 `mw_sandbox::mapping`）。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 基础熔炉的工位名。
const HEARTH: &str = "furnace";

/// `(工位, 输入, 件数, 产出, 工时毫秒)`，产出都是一件。
const RECIPES: &[(&str, &str, u32, &str, u64)] = &[
    ("furnace", "tin_ore", 1, "ingot_tin", 4000),
    ("furnace", "zinc_ore", 1, "ingot_zinc", 4000),
    ("furnace", "nickel_ore", 1, "ingot_nickel", 4000),
    ("furnace_t2", "ore_tungsten", 1, "ingot_tungsten", 8000),
    ("furnace_t2", "slag", 1, "ingot_lead", 4000),
    ("centrifuge_t2", "tailings", 4, "ingot_gold", 4000),
    ("separator_t3", "slag", 4, "ingot_chromium", 5000),
    ("separator_t3", "ingot_lead", 4, "ingot_silver", 5000),
    ("centrifuge_t2", "ingot_nickel", 8, "ingot_platinum", 8000),
    ("crusher", "coal", 1, "powder_coal", 2000),
    ("crusher", "charcoal", 1, "powder_carbon", 2000),
    // 六档机壳要把钨锭打成粉再烧结。
    ("crusher", "ingot_tungsten", 1, "powder_tungsten", 4000),
    ("crusher", "ore_sulfur", 1, "powder_sulfur", 2000),
    ("crusher", "quartz", 1, "powder_quartz", 2000),
    ("crusher", "specialty_resin_vine", 1, "powder_resin", 2000),
    ("furnace", "quartz", 1, "boule_quartz", 4000),
    ("former_t1", "powder_resin", 2, "tube_resin", 3000),
    ("former_t1", "powder_plastic", 2, "tube_plastic", 3000),
    ("former_t1", "powder_rubber", 2, "tube_rubber", 3000),
    ("press", "powder_resin", 2, "plate_resin", 3000),
    ("furnace", "clay", 1, "brick", 4000),
    ("furnace", "glass", 1, "boule_glass", 4000),
    ("crusher", "specialty_red_crystal", 1, "red_crystal", 2000),
];

/// 可接入的原料来源配方。`exists` 判断物品键是否已登记，缺料或缺工位的配方跳过。
pub fn source_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|(_, input, _, output, _)| exists(input) && exists(output))
        .filter_map(|&(station, input, count, output, time_ms)| {
            // 基础熔炉烧燃料，不耗电，与沙盒的铁、铜冶炼一致。
            let energy = if station == HEARTH {
                0
            } else {
                energy_for(station_balance(station)?, time_ms)
            };
            Some(
                json!({"id": format!("{PROVISIONAL_PREFIX}source_{output}_{station}"),
                "station": station,
                "output": {"item": output, "count": 1},
                "inputs": [{"item": input, "count": count}],
                "time_ms": time_ms, "energy": energy}),
            )
        })
        .collect()
}
