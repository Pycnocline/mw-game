//! 农业后期物品机器的暂定配方（待平衡、待设计）：锯木台、晾晒架、纺车、织机。
//!
//! 分片 `bio-cls-machine-later` 只给了这几台机器的输入输出类别，数量与耗时大多写 `null`、
//! 输入是文字键，“待设计”里点名：锯木台的用水量、出板基数与锯末数量，晾晒架、纺车、织机的耗时与出量。
//! 这里按已登记物品落一版：锯木台一根原木出 5 块板（手工 4 块 × 125%，取自规则 `sawmill_planks`），另出 1 份锯末；
//! 用水量暂不接（物品机器配方没有流体输入）。晾晒架把香草与辣椒晒成调味料，纺车把羊毛、棉、纤维纺成线，
//! 织机把线织成布。产出或输入未登记的配方整条跳过（如晾晒架的草料，饲料归畜牧包）。
//! 物品配方只有一个产出，第二产出由 [`farm_byproducts`] 并入机器配方；编号带 `shardm_farm_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 锯木台一根原木的出板数：手工 4 块按规则 `sawmill_planks` 加 25%。
pub const SAWMILL_PLANKS: u32 = 5;

/// 一条暂定配方：工位、输入（键、份数）、主产出、第二产出、工时（毫秒）。
struct Row {
    tag: &'static str,
    station: &'static str,
    input: (&'static str, u32),
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    ms: u64,
}

const fn row(
    tag: &'static str,
    station: &'static str,
    input: (&'static str, u32),
    main: (&'static str, u32),
    side: Option<(&'static str, u32)>,
    ms: u64,
) -> Row {
    Row {
        tag,
        station,
        input,
        main,
        side,
        ms,
    }
}

/// 暂定配方表。
const ROWS: &[Row] = &[
    row(
        "plank_log",
        "sawmill_t1",
        ("log", 1),
        ("plank", SAWMILL_PLANKS),
        Some(("sawdust", 1)),
        12_000,
    ),
    row(
        "plank_birch",
        "sawmill_t1",
        ("log_birch", 1),
        ("plank", SAWMILL_PLANKS),
        Some(("sawdust", 1)),
        12_000,
    ),
    row(
        "dry_herb",
        "drying_rack",
        ("produce_herb", 1),
        ("spice_herb", 1),
        None,
        8_000,
    ),
    row(
        "dry_chili",
        "drying_rack",
        ("produce_chili", 1),
        ("spice_chili", 1),
        None,
        8_000,
    ),
    row(
        "dry_grass",
        "drying_rack",
        ("grass", 1),
        ("fodder", 1),
        None,
        8_000,
    ),
    row(
        "spin_fleece",
        "spinner",
        ("fleece", 1),
        ("yarn", 1),
        None,
        3_000,
    ),
    row(
        "spin_cotton",
        "spinner",
        ("produce_cotton", 1),
        ("yarn", 1),
        None,
        3_000,
    ),
    row(
        "spin_fiber",
        "spinner",
        ("fiber", 1),
        ("yarn", 1),
        None,
        3_000,
    ),
    row(
        "weave_cloth",
        "loom",
        ("yarn", 3),
        ("cloth", 1),
        None,
        4_000,
    ),
];

fn usable(exists: &impl Fn(&str) -> bool) -> impl Iterator<Item = &'static Row> + '_ {
    ROWS.iter().filter(move |r| {
        exists(r.input.0) && exists(r.main.0) && r.side.is_none_or(|s| exists(s.0))
    })
}

fn id(r: &Row) -> String {
    format!("{PROVISIONAL_PREFIX}farm_{}", r.tag)
}

/// 农业物品机器的配方。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn farm_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    usable(exists)
        .filter_map(|r| {
            let b = station_balance(r.station)?;
            Some(json!({"id": id(r), "station": r.station,
                "output": {"item": r.main.0, "count": r.main.1},
                "inputs": [{"item": r.input.0, "count": r.input.1}],
                "time_ms": r.ms, "energy": energy_for(b, r.ms)}))
        })
        .collect()
}

/// 农业物品机器配方的第二产出：`(配方编号, 物品键, 数量)`。与 [`farm_recipes`] 同源。
pub fn farm_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    usable(exists)
        .filter_map(|r| r.side.map(|s| (id(r), s.0.to_owned(), s.1)))
        .collect()
}
