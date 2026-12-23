//! 汽车车间：汽车厂房的起步版，只做小车。冲压、焊装、喷漆、烘干各一台围着过道，南边是总装线；
//! 发动机、车轮和载具核心用手工做的送进来，以后打通南墙再接分装线。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const CAR_SHOP: HallPrint = HallPrint {
    id: "car_shop",
    terminal_block: "plant_terminal_car",
    terminal: [2, 1, 1],
    last: [37, 12, 34],
    shell,
    fixtures: &[
        ([4, 1, 9], "plant_loader:south"),
        ([9, 1, 9], "car_welder_t4:south"),
        ([14, 1, 9], "car_welder_t4:south"),
        ([19, 1, 9], "car_press_t4:south"),
        ([24, 1, 9], "car_press_t4:south"),
        ([11, 1, 10], "plant_control:south"),
        ([12, 1, 1], "plant_power:south"),
        ([6, 1, 14], "car_sprayer_t4"),
        ([13, 1, 14], "car_sprayer_t4"),
        ([21, 1, 14], "car_oven_t4"),
        ([29, 1, 14], "car_oven_t4"),
        ([17, 1, 13], "plant_control"),
        ([23, 1, 20], "plant_power:south"),
        ([5, 1, 25], "plant_loader"),
        ([10, 1, 25], "car_final_t4"),
        ([16, 1, 25], "car_final_t4"),
        ([22, 1, 25], "car_final_t4"),
        ([13, 1, 24], "plant_control"),
        ([17, 1, 24], "plant_power"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_item_in"),
        ([0, 1, 14], "port_item_in"),
        ([0, 1, 16], "port_item_in"),
        ([37, 1, 23], "port_item_out"),
        ([37, 1, 2], "port_energy_t4"),
        ([37, 1, 4], "port_energy_t4"),
        ([4, 1, 0], "cleanroom_door"),
        ([4, 2, 0], "cleanroom_door"),
        ([0, 1, 11], "cleanroom_door"),
        ([0, 2, 11], "cleanroom_door"),
        ([37, 1, 27], "door_shutter"),
        ([37, 2, 27], "door_shutter"),
        ([37, 3, 27], "door_shutter"),
        ([37, 4, 27], "door_shutter"),
        ([37, 1, 28], "door_shutter"),
        ([37, 2, 28], "door_shutter"),
        ([37, 3, 28], "door_shutter"),
        ([37, 4, 28], "door_shutter"),
        ([37, 1, 29], "door_shutter"),
        ([37, 2, 29], "door_shutter"),
        ([37, 3, 29], "door_shutter"),
        ([37, 4, 29], "door_shutter"),
        ([37, 1, 30], "door_shutter"),
        ([37, 2, 30], "door_shutter"),
        ([37, 3, 30], "door_shutter"),
        ([37, 4, 30], "door_shutter"),
        ([37, 1, 31], "door_shutter"),
        ([37, 2, 31], "door_shutter"),
        ([37, 3, 31], "door_shutter"),
        ([37, 4, 31], "door_shutter"),
    ],
};

/// 白墙配深色钢柱，一圈带形窗；屋顶过道上方采光，机器上方铺过滤单元，北过道上一排排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 9 == 1;
    match (y, z) {
        (0, _) => "concrete",
        (12, 3 | 6 | 9 | 15 | 18 | 27 | 30) if !pillar => "plant_filter_t1",
        (12, 12) if x % 5 == 3 => "plant_exhaust",
        (12, 11 | 21..=24) if !pillar => "plant_glass",
        (12, _) => "plant_roof",
        (_, 0 | 34) if pillar => "plant_column",
        (4..=6, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
