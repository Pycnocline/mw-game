//! 光伏厂的设备与中间料：方块、物品和配方（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是一个工位，自己放、自己拆；要多出组件就多摆几个。

use crate::whole_machines::{parts, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 9] = [
    ("plant_terminal_solar", "光伏厂终端", &parts(16, 4, 4)),
    ("pv_caster_t5", "硅料铸锭炉", &parts(40, 8, 2)),
    ("pv_saw_t5", "硅片线切机", &parts(24, 16, 2)),
    ("pv_diffuser_t5", "扩散炉管组", &parts(32, 4, 2)),
    ("pv_printer_t5", "电极丝印机", &parts(16, 8, 3)),
    ("pv_laminator_t5", "组件层压机", &parts(24, 8, 2)),
    ("pv_coater_t6", "减反膜镀膜机", &parts(40, 8, 4)),
    ("pv_printer_t6", "细栅丝印机", &parts(20, 12, 4)),
    ("pv_laminator_t6", "双玻层压机", &parts(40, 12, 4)),
];

/// 厂内流转的料：编号、名字、颜色。
const GOODS: [Good; 5] = [
    ("silicon_brick", "多晶硅锭", 0x5c_66_76),
    ("pv_junction", "扩散硅片", 0x3b_4a_78),
    ("pv_cell", "光伏电池片", 0x24_3a_7c),
    ("pv_junction_coated", "镀膜硅片", 0x1d_2a_66),
    ("pv_cell_fine", "高效电池片", 0x14_1f_52),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
};
