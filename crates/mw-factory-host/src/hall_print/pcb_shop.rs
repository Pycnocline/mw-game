//! 电路板车间：电路板厂房的起步版，单面板一条线折成两排，北排压基板、钻孔、蚀刻，南排阻焊到检测。
//! 每排工位首尾相接成一组，西头上下料台，背后配电柜，正面控制柜。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const PCB_SHOP: HallPrint = HallPrint {
    id: "pcb_shop",
    terminal_block: "plant_terminal_pcb",
    terminal: [1, 1, 1],
    last: [32, 8, 16],
    shell,
    fixtures: &[
        ([3, 1, 5], "plant_loader:south"),
        ([8, 1, 5], "pcb_foil_mill_t4:south"),
        ([12, 1, 5], "pcb_press_t4:south"),
        ([16, 1, 5], "pcb_drill_t4:south"),
        ([20, 1, 5], "pcb_etcher_t4:south"),
        ([24, 1, 5], "pcb_etcher_t4:south"),
        ([7, 1, 2], "plant_power:south"),
        ([6, 1, 6], "plant_control:south"),
        ([3, 1, 12], "plant_loader:south"),
        ([7, 1, 12], "pcb_printer_t4:south"),
        ([12, 1, 12], "pcb_mounter_t4:south"),
        ([16, 1, 12], "pcb_reflow_t4:south"),
        ([20, 1, 12], "pcb_reflow_t4:south"),
        ([24, 1, 12], "pcb_tester_t4:south"),
        ([27, 1, 12], "pcb_tester_t4:south"),
        ([7, 1, 9], "plant_power:south"),
        ([6, 1, 13], "plant_control:south"),
        ([10, 1, 13], "plant_control:south"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 7], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([9, 1, 16], "port_fluid_in_t1"),
        ([15, 1, 16], "port_fluid_in_t1"),
        ([32, 1, 12], "port_item_out"),
        ([32, 1, 2], "port_energy_t4"),
        ([32, 1, 4], "port_energy_t4"),
        ([22, 1, 16], "cleanroom_door"),
        ([22, 2, 16], "cleanroom_door"),
    ],
};

/// 南墙一整条玻璃，两排设备上方铺过滤单元，过道上方采光，北过道上开一台排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 8 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (8, 4 | 11) if x % 3 == 1 => "plant_filter_t1",
        (8, 1) if x == 15 => "plant_exhaust",
        (8, 7 | 14) if !pillar => "plant_glass",
        (8, _) => "plant_roof",
        (_, 0 | 16) if pillar => "plant_column",
        (3..=6, 16) => "plant_glass",
        (5..=6, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
