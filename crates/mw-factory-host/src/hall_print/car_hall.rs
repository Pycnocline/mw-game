//! 汽车厂房：北排从东到西是冲压、焊装、喷漆、烘干，车身走到西头折回来；中间一排是卡车和小车总装线，
//! 南排是工程车总装线和发动机、车轮、驾驶舱三条分装线。东墙一道大卷帘门对着过道。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CAR: HallPrint = HallPrint {
    id: "car_hall",
    terminal_block: "plant_terminal_car",
    terminal: [2, 1, 1],
    last: [73, 13, 37],
    shell,
    fixtures: &[
        ([61, 1, 9], "car_press_t4:south"),
        ([52, 1, 9], "car_welder_t4:south"),
        ([47, 1, 9], "car_welder_t4:south"),
        ([42, 1, 9], "car_welder_t4:south"),
        ([37, 1, 9], "plant_loader:south"),
        ([47, 1, 1], "plant_power:south"),
        ([47, 1, 10], "plant_control:south"),
        ([27, 1, 9], "car_sprayer_t4:south"),
        ([10, 1, 9], "car_oven_t4:south"),
        ([21, 1, 15], "truck_final_t4"),
        ([54, 1, 15], "car_final_t4"),
        ([21, 1, 28], "digger_final_t4"),
        ([46, 1, 28], "car_engine_line_t4"),
        ([57, 1, 28], "car_tyre_press_t4"),
        ([66, 1, 28], "car_dash_line_t4"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_item_in"),
        ([0, 1, 15], "port_item_in"),
        ([0, 1, 17], "port_item_in"),
        ([0, 1, 19], "port_item_in"),
        ([0, 1, 21], "port_item_in"),
        ([0, 1, 23], "port_item_in"),
        ([73, 1, 12], "port_item_out"),
        ([73, 1, 2], "port_energy_t4"),
        ([73, 1, 4], "port_energy_t4"),
        ([73, 1, 6], "port_energy_t4"),
        ([73, 1, 8], "port_energy_t4"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
        ([0, 1, 12], "cleanroom_door"),
        ([0, 2, 12], "cleanroom_door"),
        ([73, 1, 23], "door_shutter"),
        ([73, 2, 23], "door_shutter"),
        ([73, 3, 23], "door_shutter"),
        ([73, 4, 23], "door_shutter"),
        ([73, 1, 24], "door_shutter"),
        ([73, 2, 24], "door_shutter"),
        ([73, 3, 24], "door_shutter"),
        ([73, 4, 24], "door_shutter"),
        ([73, 1, 25], "door_shutter"),
        ([73, 2, 25], "door_shutter"),
        ([73, 3, 25], "door_shutter"),
        ([73, 4, 25], "door_shutter"),
        ([73, 1, 26], "door_shutter"),
        ([73, 2, 26], "door_shutter"),
        ([73, 3, 26], "door_shutter"),
        ([73, 4, 26], "door_shutter"),
        ([73, 1, 27], "door_shutter"),
        ([73, 2, 27], "door_shutter"),
        ([73, 3, 27], "door_shutter"),
        ([73, 4, 27], "door_shutter"),
    ],
};

/// 白墙配深色钢柱，南北各两条带形窗；屋顶过道上方采光，机器上方铺过滤单元，正中一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 1;
    match (y, z) {
        (0, _) => "concrete",
        (13, 3 | 6 | 9 | 16 | 19 | 22 | 29 | 32 | 35) if !pillar => "plant_filter_t1",
        (13, 12) if x % 6 == 3 => "plant_exhaust",
        (13, 11 | 13 | 24..=26) if !pillar => "plant_glass",
        (13, _) => "plant_roof",
        (_, 0 | 37) if pillar => "plant_column",
        (3..=5 | 9..=10, 0 | 37) => "plant_window_band",
        (12, _) => "plant_truss",
        _ => "plant_wall",
    }
}
