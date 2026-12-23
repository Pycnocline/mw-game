//! 水泥厂的设备与中间料：方块、物品和配方（数量全部暂定）。工序归厂房那一侧。
//!
//! 每台设备是一个工位，挨着各厂共用的柜子和上下料台才开工；要多出水泥就多摆几台。

use crate::whole_machines::{parts, Entry, Good, Topic};

/// 编号、名字和配料。
const MACHINES: [Entry; 8] = [
    ("plant_terminal_cement", "水泥厂房终端", &parts(16, 4, 4)),
    ("cement_crusher_t3", "石料破碎机", &parts(16, 16, 1)),
    ("cement_raw_mill_t3", "生料磨", &parts(32, 16, 1)),
    ("cement_preheater_t3", "预热塔", &parts(48, 4, 1)),
    ("cement_kiln_t3", "回转窑", &parts(64, 16, 2)),
    ("cement_cooler_t3", "篦冷机", &parts(24, 12, 1)),
    ("cement_finish_mill_t3", "水泥磨", &parts(32, 16, 1)),
    ("cement_caster_t3", "预制件成型台", &parts(24, 8, 2)),
];

/// 从碎石到水泥的各级料：编号、名字、颜色。
const GOODS: [Good; 6] = [
    ("cement_feed", "破碎生料", 0xa8_9c_86),
    ("raw_meal", "生料粉", 0xc2_b6_9c),
    ("hot_meal", "预热生料", 0xd0_a8_72),
    ("clinker_hot", "热熟料", 0xc8_5a_30),
    ("clinker", "熟料", 0x55_55_50),
    ("cement", "水泥", 0x9a_9c_98),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &MACHINES,
    goods: &GOODS,
};
