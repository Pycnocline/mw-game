//! 盖厂房用的方块：成片的结构件一批出很多件，拆成工位的设备按三分之一台收料，
//! 另有混凝土和厂房门的配方（数量暂定）。
//!
//! 一座厂房要几千到几万块结构件，所以它们不按机器壳的价钱一件一做，也不用电路。
//! 规则按部件种类给：加一种结构件只要把方块名写进对应那一组。

use serde_json::{json, Value};

use super::balance::{assembled_cost, energy_for_time, PROVISIONAL_PREFIX};
use super::shell_era::{era_metal, shell_era};
use super::shell_recipes::shell_tier;

/// 一批的产出件数和配料。
type Batch<'a> = (u32, &'a [(&'a str, u32)]);

/// 一类部件：方块名，和它们共用的一批用料。
type Group = (&'static [&'static str], Batch<'static>);

/// 成片铺的部件，都在装配机里做。
const GROUPS: [Group; 5] = [
    // 墙、屋顶、柱、桁架、壁板：铁板加石头。
    (
        &[
            "plant_wall",
            "plant_roof",
            "plant_column",
            "plant_truss",
            "plant_siding",
            "plant_housing",
        ],
        (16, &[("iron_plate", 4), ("stone", 4)]),
    ),
    // 采光件：玻璃加铁边框。
    (
        &["plant_glass", "plant_window_band", "shell_window"],
        (16, &[("glass", 6), ("iron_plate", 2)]),
    ),
    // 洁净壁板，跟着洁净室在信息时代用钛。
    (
        &["cleanroom_panel"],
        (16, &[("plate_titanium", 2), ("glass", 4)]),
    ),
    // 电气时代厂房就要装的一档过滤单元。
    (
        &["plant_filter_t1"],
        (8, &[("plate_aluminum", 2), ("gear_aluminum", 1)]),
    ),
    (
        &["plant_filter_t2", "plant_filter_t3"],
        (4, &[("plate_titanium", 2), ("gear_titanium", 1)]),
    ),
];

/// 拆成工位的设备：一台拆成几个工位摆，一个工位的料约是同档整台的三分之一。
/// 加一种工位只要把方块名写进来，用料按档位和时代自动算。
const STATIONS: &[&str] = &[
    // 汽车厂
    "car_press_t4",
    "car_welder_t4",
    "car_sprayer_t4",
    "car_oven_t4",
    "car_engine_line_t4",
    "car_tyre_press_t4",
    "car_dash_line_t4",
    "car_final_t4",
    "truck_final_t4",
    "digger_final_t4",
    // 造船厂
    "ship_cutter_t4",
    "ship_welder_t4",
    "ship_sprayer_t4",
    "ship_screw_t4",
    "ship_rudder_t4",
    "ship_dock_t4",
    "ship_outfit_t4",
    // 港口
    "dock_office_t4",
    "quay_crane_t4",
    // 铝厂
    "alum_digester_t4",
    "alum_precipitator_t4",
    "alum_calciner_t4",
    "alum_cell_t4",
    "alum_caster_t4",
    "alum_mill_t4",
    "alum_press_t4",
    // 玻璃厂
    "glass_soda_kiln_t3",
    "glass_pot_kiln_t3",
    "glass_batcher_t4",
    "glass_melter_t4",
    "glass_float_bath_t4",
    "glass_lehr_t4",
    "glass_cutter_t4",
    "glass_temperer_t4",
    "glass_polisher_t4",
    // 电池厂
    "battery_mixer_t5",
    "battery_coater_t5",
    "battery_dryer_t5",
    "battery_calender_t5",
    "battery_slitter_t5",
    "battery_winder_t5",
    "battery_filler_t5",
    "battery_formation_t5",
    "battery_packer_t5",
    // 半导体厂
    "crystal_puller_t5",
    "wafer_saw_t5",
    "wafer_saw_t6",
    "wafer_saw_t7",
    "wafer_cleaner_t5",
    "wafer_implanter_t5",
    "film_coater_t5",
    "wafer_stepper_t5",
    "wafer_stepper_t6",
    "wafer_stepper_t7",
    "wafer_etcher_t5",
    "wafer_etcher_t6",
    "wafer_etcher_t7",
    // 封装厂
    "frame_stamper_t5",
    "die_bonder_t5",
    "wire_bonder_t5",
    "mold_press_t5",
    "trim_tester_t5",
    "flip_bonder_t6",
    "stack_bonder_t7",
];

/// 一个工位的配方：板和齿轮取整台的三分之一（向上取整），电路板向下取整，另要一根本档电缆。
fn station(key: &str) -> Value {
    let tier = shell_tier(key);
    let whole = assembled_cost(tier);
    let (plate, gear) = era_metal(shell_era(key));
    let cable = format!("cable_t{tier}");
    let inputs = [
        (plate, whole.plates.div_ceil(3)),
        (gear, whole.gears.div_ceil(3)),
        ("circuit", (whole.circuits / 3).max(1)),
        (cable.as_str(), 1),
    ];
    assembler(
        &format!("{PROVISIONAL_PREFIX}shell_{key}"),
        key,
        (1, &inputs),
        tier,
    )
}

/// 排风扇和它们一样按批做。
const EXHAUST: Group = (&["plant_exhaust"], (4, &[("iron_plate", 4), ("gear", 2)]));

fn assembler(id: &str, key: &str, (count, inputs): Batch, tier: u8) -> Value {
    let time_ms = assembled_cost(tier).time_ms;
    let inputs: Vec<_> = inputs
        .iter()
        .map(|&(item, count)| json!({"item": item, "count": count}))
        .collect();
    json!({"id": id, "station": "assembler", "output": {"item": key, "count": count},
        "inputs": inputs, "time_ms": time_ms, "energy": energy_for_time(time_ms)})
}

/// `key` 是成片铺的部件或工位时给出它的配方。
pub(super) fn building_shell(key: &str) -> Option<Value> {
    if STATIONS.contains(&key) {
        return Some(station(key));
    }
    let (_, batch) = GROUPS
        .iter()
        .chain([&EXHAUST])
        .find(|(keys, _)| keys.contains(&key))?;
    let id = format!("{PROVISIONAL_PREFIX}shell_{key}");
    Some(assembler(&id, key, *batch, shell_tier(key)))
}

/// 图纸里不是机器壳的整批方块：名字、一批用料。
const LOOSE: [(&str, Batch<'static>); 4] = [
    ("concrete", (16, &[("sand", 4), ("cobble", 4)])),
    ("fence_steel", (16, &[("iron_plate", 2)])),
    ("catwalk_ladder_steel", (8, &[("iron_plate", 2)])),
    ("vault_lamp", (8, &[("glass", 4), ("wire", 4)])),
];

/// 图纸里不是机器壳的方块：混凝土、护栏、梯架、灯和厂房门。缺料或缺产物的那一条跳过。
pub(super) fn building_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    for (key, batch) in LOOSE {
        if exists(key) && batch.1.iter().all(|i| exists(i.0)) {
            let id = format!("{PROVISIONAL_PREFIX}{key}");
            out.push(assembler(&id, key, batch, 1));
        }
    }
    if ["door_steel", "iron_plate"].iter().all(|k| exists(k)) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}door_steel"), "station": "workbench",
            "shape": ["PP", "PP", "PP"], "key": {"P": "iron_plate"},
            "output": {"item": "door_steel", "count": 1}}),
        );
    }
    if ["door_shutter", "iron_plate", "linkage"]
        .iter()
        .all(|k| exists(k))
    {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}door_shutter"), "station": "workbench",
            "shape": ["PPP", "LLL"], "key": {"P": "iron_plate", "L": "linkage"},
            "output": {"item": "door_shutter", "count": 2}}),
        );
    }
    out
}
