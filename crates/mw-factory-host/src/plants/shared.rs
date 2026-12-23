//! 所有工厂共用的部件：外壳、门、过滤单元、排风扇、出入口与能量口。

use mw_mod_plant::{Module, Part, PortKind};
use mw_plant_hall::Capability;

/// 每块过滤单元的风量（暂定）。
const FILTER_AIRFLOW: u64 = 500;

/// 算作厂房外壳的方块：洁净壁板、通用厂房件，以及混凝土和玻璃。
const WALLS: [&str; 12] = [
    "cleanroom_panel",
    "plant_wall",
    "plant_roof",
    "plant_window_band",
    "plant_column",
    "plant_truss",
    "plant_siding",
    "plant_glass",
    "plant_housing",
    "shell_window",
    "concrete",
    "glass",
];

/// 设备的配套组件，哪种厂房都能用。
pub(crate) const MODULES: [(&str, Module); 6] = [
    ("plant_control", Module::Control),
    ("plant_power", Module::Power),
    ("plant_loader", Module::Loader),
    ("plant_furnace", Module::Furnace),
    ("plant_cooler", Module::Cooler),
    ("plant_pump", Module::Pump),
];

/// 同样不漏的管线与设备外壳，方块名加 `_t0` 至 `_t7`，没有的档位跳过。
const SEALED_PREFIXES: [&str; 5] = [
    "fluid_pipe",
    "pipe",
    "cable",
    "shell",
    "fission_core_casing",
];

/// 门；开着的那种外观名字后面加 `_open`。
const DOORS: [&str; 3] = ["cleanroom_door", "door_shutter", "door_steel"];

/// 是不是普通的墙或门；换成别的密封方块也不影响厂房。
pub(crate) fn is_plain_shell(name: &str) -> bool {
    WALLS.contains(&name) || DOORS.contains(&name)
}

/// 逐个交出共用部件的方块名与作用。
pub(super) fn parts(mut put: impl FnMut(&str, Part)) {
    for wall in WALLS {
        put(wall, Part::Wall);
    }
    // 管道和线缆自带密封套，可以直接穿墙；设备外壳围成的池子和堆芯井也不漏。
    for tier in 0..=7 {
        for prefix in SEALED_PREFIXES {
            put(&format!("{prefix}_t{tier}"), Part::Wall);
        }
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
    for (name, kind) in MODULES {
        put(name, Part::Module(kind));
    }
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
