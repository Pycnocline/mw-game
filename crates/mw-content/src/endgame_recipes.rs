//! 终局机器配方的暂定接入（待平衡、待设计）：致密压缩机与星核燃料合成器。
//!
//! 数量与工时取自分片（`endgame-cls-dense-core`、`endgame-cls-component-1`）；分片没给的由本文件补，全部暂定：
//! - 吸收的物品形态：金属取锭，石英、硫、煤、树脂取粉，红晶取红晶本体，一份对应一个物品；
//!   玄武岩粉（`basalt_dust`）原先没有物品，现由本文件登记（见 [`basalt_item_rows`]），来源是
//!   压碎机粉碎冷却玄武岩方块（`cooled_basalt`，熔岩遇水所成），暂定一块出两份、4 秒。
//! - 合成器耗时分片写 `pending`，这里取 20 秒；功率档见 `balance`。机器的电口档位按五档（电网最高有电源的一档，
//!   与洁净车间高档控制器同样的做法），分片写的六档没有同档电源。
//! - 压缩机按一整批（目标份数）一次吸入再出一颗核；分片的“每秒吸收 100 份、轮转”规则（`Compressor`）
//!   留待规则接线，因此输入口容量按批量放大（见 `shell_machines.json`）。
//!
//! 配方编号带 `shardm_endgame_` 前缀，便于整体检索与替换。

use crate::shard::load_shard;
use crate::shard_items::{energy_for, station_balance, ENDGAME_GROUPS, PROVISIONAL_PREFIX};
use mw_items::{Catalog, DataError};
use serde_json::{json, Value};

/// 致密压缩机工位名。
pub const COMPRESSOR_STATION: &str = "dense_compressor";
/// 星核燃料合成器工位名。
pub const SYNTH_STATION: &str = "star_fuel_synthesizer";
/// 合成器的暂定工时，毫秒（分片写 `pending`）。
const SYNTH_MS: u64 = 20_000;

/// 材料名到吸收物品键；没有对应物品的返回 `None`。
fn absorbed_item(material: &str) -> Option<String> {
    match material {
        "iron" | "copper" | "tin" | "zinc" | "lead" | "nickel" | "gold" => {
            Some(format!("ingot_{material}"))
        }
        "quartz" | "sulfur" | "coal" | "resin" => Some(format!("powder_{material}")),
        "red_crystal" => Some("item_red_crystal".to_owned()),
        "basalt_dust" => Some("basalt_dust".to_owned()),
        _ => None,
    }
}

fn stack(key: &str, n: u64) -> Value {
    json!({"item": key, "count": n})
}

/// 压碎机粉碎一块冷却玄武岩的出粉份数（暂定）。
const BASALT_DUST_PER_BLOCK: u64 = 2;
/// 压碎机粉碎冷却玄武岩的工位名。
const BASALT_STATION: &str = "crusher";

/// 玄武岩粉物品行（暂定新物品，由 [`append_endgame_recipes`] 追加）。
pub fn basalt_item_rows() -> Vec<Value> {
    vec![
        json!({"key": "basalt_dust", "name": "玄武岩粉", "category": "material",
                "max_stack": 64, "color": 5_921_380}),
    ]
}

/// 三档批量钻机的物品与方块键。
pub const DRILL_KEYS: [&str; 3] = ["bulk_drill_t1", "bulk_drill_t2", "bulk_drill_t3"];
/// 批量钻机的装配工位。
const DRILL_STATION: &str = "assembler";
/// 装配机不在平衡表里：每件固定 4 秒、一档功率（暂定）。
pub(crate) const ASSEMBLE_MS: u64 = 4_000;
/// 三档批量钻机的暂定装配配方 `(产出, 配料)`：致密核做主料，高档吃低档。
const DRILL_RECIPES: [(&str, [(&str, u64); 2]); 3] = [
    (
        "bulk_drill_t1",
        [("dense_core_iron", 1), ("dense_core_copper", 1)],
    ),
    (
        "bulk_drill_t2",
        [("bulk_drill_t1", 4), ("dense_core_coal", 1)],
    ),
    (
        "bulk_drill_t3",
        [("bulk_drill_t2", 4), ("dense_core_quartz", 1)],
    ),
];
/// 三档并行熔炉控制器与机壳的物品与方块键。
pub const BULK_FURNACE_KEYS: [&str; 4] = [
    "bulk_furnace_t1",
    "bulk_furnace_t2",
    "bulk_furnace_t3",
    "bulk_furnace_casing",
];
/// 并行熔炉的暂定装配配方，每项 `(产出, 配料)`。
const BULK_FURNACE_RECIPES: [(&str, [(&str, u64); 2]); 4] = [
    (
        "bulk_furnace_t1",
        [("dense_core_nickel", 1), ("dense_core_zinc", 1)],
    ),
    (
        "bulk_furnace_t2",
        [("bulk_furnace_t1", 4), ("dense_core_tin", 1)],
    ),
    (
        "bulk_furnace_t3",
        [("bulk_furnace_t2", 4), ("dense_core_gold", 1)],
    ),
    (
        "bulk_furnace_casing",
        [("iron_ingot", 16), ("copper_ingot", 8)],
    ),
];

/// 批量钻机的放置物品行（暂定新方块，方块由终局包登记）。
pub fn bulk_drill_item_rows() -> Vec<Value> {
    ["一型", "二型", "三型"]
        .iter()
        .enumerate()
        .map(|(i, mark)| {
            json!({"key": format!("bulk_drill_t{}", i + 1), "name": format!("批量钻机{mark}"),
                   "category": "device", "max_stack": 64, "color": 9_211_020})
        })
        .collect()
}

/// 终局机器配方，输入物品须已登记（调用方保证终局物品已追加）。
pub fn endgame_recipes() -> Result<Vec<Value>, DataError> {
    let mut out = Vec::new();
    let group = ENDGAME_GROUPS
        .iter()
        .find(|g| g.name == "endgame-cls-dense-core")
        .ok_or_else(|| DataError("缺少 endgame-cls-dense-core 分组".into()))?;
    let shard = load_shard(group.json).map_err(|e| DataError(e.to_string()))?;
    if let Some(b) = station_balance(COMPRESSOR_STATION) {
        for e in shard.entries.iter().filter(|e| e.kind == "item") {
            let Some(r) = e
                .fields
                .get("recipes")
                .and_then(Value::as_array)
                .and_then(|l| l.first())
            else {
                continue;
            };
            let input = r["inputs"].get(0);
            let (Some(material), Some(n), Some(ms)) = (
                input.and_then(|i| i.get(0)).and_then(Value::as_str),
                input.and_then(|i| i.get(1)).and_then(Value::as_u64),
                r["ms"].as_u64(),
            ) else {
                continue;
            };
            let Some(item) = absorbed_item(material) else {
                continue;
            };
            let core = e.id.trim_start_matches("base:");
            out.push(json!({
                "id": format!("{PROVISIONAL_PREFIX}endgame_dense_{core}"),
                "station": COMPRESSOR_STATION,
                "output": stack(core, 1),
                "inputs": [stack(&item, n)],
                "time_ms": ms,
                "energy": energy_for(b, ms),
            }));
        }
    }
    // 同一工位里工时短的排前面：展示世界与窗口默认先看到跑得快的配方。
    out.sort_by_key(|r: &Value| r["time_ms"].as_u64().unwrap_or(0));
    // 玄武岩粉的来源：压碎机粉碎冷却玄武岩（暂定 1 块出 2 份、4 秒）。
    if let Some(b) = station_balance(BASALT_STATION) {
        out.push(json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_crush_basalt"),
            "station": BASALT_STATION,
            "output": stack("basalt_dust", BASALT_DUST_PER_BLOCK),
            "inputs": [stack("cooled_basalt", 1)],
            "time_ms": b.default_ms,
            "energy": energy_for(b, b.default_ms),
        }));
    }
    if let Some(b) = station_balance(SYNTH_STATION) {
        out.push(json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_star_fuel"),
            "station": SYNTH_STATION,
            "output": stack("star_core_fuel", 50),
            "inputs": [stack("star_fuel_feedstock", 100), stack("stellar_particle", 1)],
            "time_ms": SYNTH_MS,
            "energy": energy_for(b, SYNTH_MS),
        }));
    }
    let machines = DRILL_RECIPES.iter().chain(&BULK_FURNACE_RECIPES);
    let machines = machines.map(|(made, inputs)| (*made, inputs.to_vec()));
    for (made, inputs) in machines.chain(crate::endgame_scale::recipes()) {
        out.push(json!({
            "id": format!("{PROVISIONAL_PREFIX}endgame_{made}"),
            "station": DRILL_STATION,
            "output": stack(made, 1),
            "inputs": inputs.iter().map(|(k, n)| stack(k, *n)).collect::<Vec<_>>(),
            "time_ms": ASSEMBLE_MS,
            "energy": ASSEMBLE_MS / crate::shard_items::STEP_MS,
        }));
    }
    out.extend(crate::endgame_forge_recipes::forge_recipes());
    Ok(out)
}

/// 并行熔炉的物品行。
pub fn bulk_furnace_item_rows() -> Vec<Value> {
    [
        "并行熔炉一型",
        "并行熔炉二型",
        "并行熔炉三型",
        "并行熔炉机壳",
    ]
    .iter()
    .zip(BULK_FURNACE_KEYS)
    .map(|(name, key)| {
        json!({"key": key, "name": name, "category": "device", "max_stack": 64,
                   "color": 9_211_020})
    })
    .collect()
}

/// 把终局机器配方追加到物品表；终局物品须已先追加。返回追加的配方数。
pub fn append_endgame_recipes(catalog: &mut Catalog) -> Result<usize, DataError> {
    let recipes = endgame_recipes()?;
    let n = recipes.len();
    let mut items = basalt_item_rows();
    items.extend(bulk_drill_item_rows());
    items.extend(bulk_furnace_item_rows());
    items.extend(crate::endgame_scale::item_rows());
    catalog.append(
        &json!({ "items": items }).to_string(),
        &json!({ "recipes": recipes }).to_string(),
    )?;
    Ok(n)
}
