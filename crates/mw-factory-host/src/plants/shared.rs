//! 所有工厂共用的部件：外壳、门、过滤单元、排风扇、出入口与能量口。

use mw_mod_plant::{Part, PortKind};
use mw_plant_hall::Capability;

/// 每块过滤单元的风量（暂定）。
const FILTER_AIRFLOW: u64 = 500;

/// 算作厂房外壳的方块：洁净壁板、通用厂房件，以及混凝土和玻璃。
const WALLS: [&str; 10] = [
    "cleanroom_panel",
    "plant_wall",
    "plant_roof",
    "plant_window_band",
    "plant_column",
    "plant_truss",
    "plant_siding",
    "plant_glass",
    "concrete",
    "glass",
];

/// 门；开着的那种外观名字后面加 `_open`。
const DOORS: [&str; 3] = ["cleanroom_door", "door_shutter", "door_steel"];

/// 逐个交出共用部件的方块名与作用。
pub(super) fn parts(mut put: impl FnMut(&str, Part)) {
    for wall in WALLS {
        put(wall, Part::Wall);
    }
    for door in DOORS {
        put(door, Part::Door { open: false });
        put(&format!("{door}_open"), Part::Door { open: true });
    }
    for grade in 1..=3 {
        let filter = Part::Provider {
            capability: Capability::Filter(grade),
            amount: FILTER_AIRFLOW,
            shell: true,
        };
        put(&format!("plant_filter_t{grade}"), filter);
    }
    let fan = Part::Provider {
        capability: Capability::Exhaust,
        amount: 1,
        shell: true,
    };
    put("plant_exhaust", fan);
    put("port_item_in", Part::Port(PortKind::In));
    put("port_item_out", Part::Port(PortKind::Out));
    for tier in 1..=7 {
        put(&format!("port_fluid_in_t{tier}"), Part::Port(PortKind::In));
        put(
            &format!("port_fluid_out_t{tier}"),
            Part::Port(PortKind::Out),
        );
        put(&format!("port_energy_t{tier}"), Part::Port(PortKind::Power));
    }
}
