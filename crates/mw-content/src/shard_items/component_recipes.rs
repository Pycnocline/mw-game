//! 组件与首件菌种的暂定配方（待平衡），设计见 `docs/design/industry-core/single-block-controllers.md`。
//!
//! 组件（机壳、控制板、驱动件、执行件）按档位取一种金属：装配机一次做一件，组件线一批四件，
//! 材料比手工装配少 10%，向上取整（`mw_machine::industry_misc_later::ComponentLine::batch_cost`）。

use serde_json::{json, Value};

use super::balance::{PROVISIONAL_PREFIX, STEP_MS};

/// 第 1 至 7 档组件用的金属：板、齿轮、杆的键。
pub(super) const METALS: [[&str; 3]; 7] = [
    ["plate_bronze", "gear_bronze", "rod_bronze"],
    ["iron_plate", "gear_iron", "rod_iron"],
    ["plate_brass", "gear_brass", "rod_brass"],
    ["plate_aluminum", "gear_aluminum", "rod_aluminum"],
    ["plate_titanium", "gear_titanium", "rod_titanium"],
    ["plate_tungsten", "gear_tungsten", "rod_tungsten"],
    ["plate_platinum", "gear_platinum", "rod_platinum"],
];
/// 组件线控制器的最低档与最高档。
pub const LINE_TIERS: std::ops::RangeInclusive<u8> = 3..=7;
/// 改走新工艺的组件：不再用装配机和组件线，配方在化工表里（二、三档铸造机浇铸，四档电解机镀铝，五档铸造控制器在氮气里覆钛，六档掺钨粉烧结，七档铂液浸渗星际微粒；控制板二档浸锡、三档电解蚀刻、四档铝基板浇铸、五档沉镍、六档钨塞、七档铂线键合），都带下一档作底坯。
const RECAST: [&str; 12] = [
    "casing_t2",
    "casing_t3",
    "casing_t4",
    "casing_t5",
    "casing_t6",
    "casing_t7",
    "control_board_t2",
    "control_board_t3",
    "control_board_t4",
    "control_board_t5",
    "control_board_t6",
    "control_board_t7",
];
/// 装配一件与一批四件的工时（毫秒）。
pub const PIECE_MS: u64 = 4000;
/// 组件线一批的工时（毫秒）。
pub const BATCH_MS: u64 = 12_000;

/// 组件线控制器的工位名，与方块名相同。
pub fn line_station(tier: u8) -> String {
    format!("component_line_controller_t{tier}")
}

/// 第 `tier` 档组件手工装配一件的材料。每条都要两种物料：单一物料的配方会抢走
/// 接力线上只送一种料的装配机（默认取第一条开得了工的配方）。
fn parts(tier: u8) -> [(&'static str, Vec<(&'static str, u64)>); 4] {
    let [plate, gear, rod] = METALS[usize::from(tier) - 1];
    [
        ("casing", vec![(plate, 4), (rod, 2)]),
        ("control_board", vec![(plate, 1), ("wire", 4)]),
        ("drive", vec![(gear, 3), (rod, 2)]),
        ("actuator", vec![(rod, 4), (gear, 1)]),
    ]
}

fn row(id: String, station: &str, out: &str, n: u32, inputs: &[(&str, u64)], ms: u64) -> Value {
    let inputs: Vec<Value> = inputs
        .iter()
        .map(|(k, n)| json!({"item": k, "count": n}))
        .collect();
    json!({"id": id, "station": station, "output": {"item": out, "count": n},
           "inputs": inputs, "time_ms": ms, "energy": ms / STEP_MS})
}

/// 组件配方：每个组件一条装配机配方、一条组件线配方（一、二、三档并在三档控制器上）。
pub fn component_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    for tier in 1..=7u8 {
        let station = line_station(tier.max(*LINE_TIERS.start()));
        for (name, need) in parts(tier) {
            let piece = format!("{name}_t{tier}");
            if RECAST.contains(&piece.as_str())
                || !exists(&piece)
                || !need.iter().all(|(k, _)| exists(k))
            {
                continue;
            }
            let id = format!("{PROVISIONAL_PREFIX}part_{piece}");
            out.push(row(id, "assembler", &piece, 1, &need, PIECE_MS));
            let batch: Vec<_> = need
                .iter()
                .map(|(k, n)| (*k, (n * 4 * 9).div_ceil(10)))
                .collect();
            let id = format!("{PROVISIONAL_PREFIX}line_{piece}");
            out.push(row(id, &station, &piece, 4, &batch, BATCH_MS));
        }
    }
    out
}

/// 首件菌种样本的手工配方。营养液与培养翻倍是流体配方，在化工表里。
pub fn culture_supply_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !(exists("culture_sample") && exists("bone_meal")) {
        return Vec::new();
    }
    let id = format!("{PROVISIONAL_PREFIX}culture_sample");
    vec![row(
        id,
        "assembler",
        "culture_sample",
        1,
        &[("bone_meal", 8)],
        PIECE_MS,
    )]
}
