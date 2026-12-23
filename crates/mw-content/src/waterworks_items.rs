//! 净水厂的设备与污泥：方块、物品和配方（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是一个工位，自己放、自己拆；废水多就多摆几座池子。

use crate::whole_machines::{parts, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 6] = [
    ("plant_terminal_water", "净水厂房终端", &parts(16, 4, 4)),
    ("water_settler_t4", "沉淀池", &parts(32, 8, 1)),
    ("water_aerator_t4", "曝气池", &parts(24, 8, 1)),
    ("water_filter_t4", "过滤罐组", &parts(24, 4, 2)),
    ("water_press_t4", "污泥压滤机", &parts(16, 12, 1)),
    ("water_evaporator_t4", "废液蒸发塔", &parts(32, 4, 2)),
];

/// 污泥和压干的泥饼：编号、名字、颜色。
const GOODS: [Good; 2] = [
    ("water_sludge", "污泥", 0x5a_4c_36),
    ("sludge_cake", "泥饼", 0x7a_66_48),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
};
