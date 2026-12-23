//! 电路板厂房：三排连续产线。北排压箔、层压、钻孔、蚀刻，中排阻焊、两台贴片机、四节回流焊炉，
//! 南排检测单面板，再翻面贴芯片、测主板。

use super::{HallPrint, PrintCell};

/// 图纸。
pub(super) const PCB_HALL: HallPrint = HallPrint {
    id: "pcb_hall",
    terminal_block: "plant_terminal_pcb",
    terminal: [1, 1, 1],
    last: [38, 8, 24],
    shell,
    fixtures: &[
        ([3, 1, 5], "plant_loader:south"),
        ([8, 1, 5], "pcb_foil_mill_t4:south"),
        ([13, 1, 5], "pcb_foil_mill_t4:south"),
        ([17, 1, 5], "pcb_press_t4:south"),
        ([21, 1, 5], "pcb_drill_t4:south"),
        ([25, 1, 5], "pcb_etcher_t4:south"),
        ([29, 1, 5], "pcb_etcher_t4:south"),
        ([7, 1, 2], "plant_power:south"),
        ([11, 1, 2], "plant_power:south"),
        ([6, 1, 6], "plant_control:south"),
        ([3, 1, 12], "plant_loader:south"),
        ([7, 1, 12], "pcb_printer_t4:south"),
        ([12, 1, 12], "pcb_mounter_t4:south"),
        ([17, 1, 12], "pcb_mounter_t4:south"),
        ([21, 1, 12], "pcb_reflow_t4:south"),
        ([25, 1, 12], "pcb_reflow_t4:south"),
        ([29, 1, 12], "pcb_reflow_t4:south"),
        ([33, 1, 12], "pcb_reflow_t4:south"),
        ([7, 1, 9], "plant_power:south"),
        ([6, 1, 13], "plant_control:south"),
        ([10, 1, 13], "plant_control:south"),
        ([3, 1, 19], "pcb_tester_t4:south"),
        ([7, 1, 19], "pcb_mounter_t5:south"),
        ([11, 1, 19], "pcb_tester_t5:south"),
        ([2, 1, 20], "plant_control:south"),
        ([0, 1, 2], "port_item_in"),
        ([0, 1, 4], "port_item_in"),
        ([0, 1, 6], "port_item_in"),
        ([0, 1, 8], "port_item_in"),
        ([0, 1, 10], "port_item_in"),
        ([0, 1, 16], "port_item_in"),
        ([0, 1, 18], "port_item_in"),
        ([8, 1, 24], "port_fluid_in_t1"),
        ([14, 1, 24], "port_fluid_in_t1"),
        ([38, 1, 19], "port_item_out"),
        ([38, 1, 2], "port_energy_t5"),
        ([38, 1, 4], "port_energy_t5"),
        ([38, 1, 6], "port_energy_t5"),
        ([30, 1, 24], "cleanroom_door"),
        ([30, 2, 24], "cleanroom_door"),
    ],
};

/// 和车间同一套外观，屋顶多两台排风扇。
fn shell([x, y, z]: PrintCell) -> &'static str {
    let pillar = x % 19 == 0;
    match (y, z) {
        (0, _) => "cleanroom_panel",
        (8, 4 | 11 | 18) if x % 3 == 1 => "plant_filter_t1",
        (8, 1) if x % 12 == 9 => "plant_exhaust",
        (8, 7 | 14 | 21) if !pillar => "plant_glass",
        (8, _) => "plant_roof",
        (_, 0 | 24) if pillar => "plant_column",
        (3..=6, 24) => "plant_glass",
        (5..=6, _) => "plant_window_band",
        _ => "plant_wall",
    }
}
