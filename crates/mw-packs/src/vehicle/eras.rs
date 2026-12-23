//! 载具部件各属哪个时代，只靠用料来卡（待平衡）。
//!
//! 铁器时代有核心、车轮、舵、推进桨和气囊布；蒸汽时代有了发动机和加热器，能造车、机动船和
//! 飞艇；电气时代有了电动机、充电口、铝制的机翼、升力桨和陀螺仪，才有飞机。钢、黄铜、铝的板和杆都要机器加工，
//! 所以不另设开关。只装部分内容、材料没登记时，保留原来的铁制配方。

use mw_items::{Catalog, DataError};

/// 换料的配方：标识（和旧配方相同）、用到的新材料、新配方。
const SWAPS: [(&str, &[&str], &str); 7] = [
    (
        "vehicle_engine",
        &["plate_steel", "linkage", "gear_brass"],
        r#"{"id": "vehicle_engine", "station": "workbench", "shape": ["SLS", "GFG", "SSS"],
            "key": {"S": "plate_steel", "L": "linkage", "G": "gear_brass", "F": "furnace"},
            "output": {"item": "vehicle_engine", "count": 1}}"#,
    ),
    (
        "vehicle_motor",
        &["plate_steel", "cable_t1", "circuit"],
        r#"{"id": "vehicle_motor", "station": "workbench", "shape": ["SWS", "WCW", "SWS"],
            "key": {"S": "plate_steel", "W": "cable_t1", "C": "circuit"},
            "output": {"item": "vehicle_motor", "count": 1}}"#,
    ),
    (
        "dock_power",
        &["plate_steel", "cable_t1", "circuit"],
        r#"{"id": "dock_power", "station": "workbench", "shape": ["SSS", "WCW", "SSS"],
            "key": {"S": "plate_steel", "W": "cable_t1", "C": "circuit"},
            "output": {"item": "dock_power", "count": 1}}"#,
    ),
    (
        "vehicle_burner",
        &["plate_brass", "rod_steel"],
        r#"{"id": "vehicle_burner", "station": "workbench", "shape": ["B B", "BFB", " R "],
            "key": {"B": "plate_brass", "F": "campfire", "R": "rod_steel"},
            "output": {"item": "vehicle_burner", "count": 1}}"#,
    ),
    (
        "vehicle_wing",
        &["plate_aluminum", "rod_aluminum"],
        r#"{"id": "vehicle_wing", "station": "workbench", "shape": ["AAA", "RRR"],
            "key": {"A": "plate_aluminum", "R": "rod_aluminum"},
            "output": {"item": "vehicle_wing", "count": 6}}"#,
    ),
    (
        "vehicle_rotor",
        &["plate_aluminum", "gear_aluminum", "rod_aluminum"],
        r#"{"id": "vehicle_rotor", "station": "workbench", "shape": ["AGA", " R "],
            "key": {"A": "plate_aluminum", "G": "gear_aluminum", "R": "rod_aluminum"},
            "output": {"item": "vehicle_rotor", "count": 1}}"#,
    ),
    (
        "vehicle_gyro",
        &["gear_aluminum", "circuit"],
        r#"{"id": "vehicle_gyro", "station": "workbench", "shape": ["CGC", "GRG", "CGC"],
            "key": {"C": "copper_ingot", "G": "gear_aluminum", "R": "circuit"},
            "output": {"item": "vehicle_gyro", "count": 1}}"#,
    ),
];

/// 全部物品都声明完以后调用。
pub(crate) fn finish(catalog: &mut Catalog) -> Result<(), DataError> {
    for (part, needs, recipe) in SWAPS {
        if needs.iter().all(|item| catalog.has_item(item)) && catalog.drop_recipe(part) {
            let recipes = format!(r#"{{"recipes": [{recipe}]}}"#);
            catalog.append(r#"{"items": []}"#, &recipes)?;
        }
    }
    Ok(())
}
