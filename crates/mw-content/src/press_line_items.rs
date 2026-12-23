//! 压板线四种部件的方块、物品和配方。用料按整条线分摊，见 [`mod@crate::shard_items::press_line_balance`]；
//! 主机架是五档压板机，造价与加装机架相同，配方随机器壳登记。成线规则见 [`mw_machine::press_line`]。

use crate::shard_items::press_line_balance::{
    press_line_part, COILER_PERCENT, COOLING_PERCENT, FURNACE_PERCENT, STAND_PERCENT,
};
use crate::whole_machines::{Entry, Topic};
use mw_machine::press_line::PART_KEYS;

/// 编号、名字和配料：加装机架、加热炉、冷却段、卷取机。
const PARTS: [Entry; 4] = [
    (PART_KEYS[0], "压板线机架", &press_line_part(STAND_PERCENT)),
    (
        PART_KEYS[1],
        "压板线加热炉",
        &press_line_part(FURNACE_PERCENT),
    ),
    (
        PART_KEYS[2],
        "压板线冷却段",
        &press_line_part(COOLING_PERCENT),
    ),
    (
        PART_KEYS[3],
        "压板线卷取机",
        &press_line_part(COILER_PERCENT),
    ),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &PARTS,
    goods: &[],
};
