//! 压板线四种部件的方块、物品和配方。用料按整条线分摊，见 [`mod@crate::shard_items::press_line_balance`]；
//! 主机架是五档压板机，造价与加装机架相同，配方随机器壳登记。成线规则见 [`mw_machine::press_line`]。

use crate::shard_items::press_line_balance::{
    press_line_part, COILER_PERCENT, COOLING_PERCENT, FURNACE_PERCENT, STAND_PERCENT,
};
use crate::whole_machine_items::{append, register, Entry};
use mw_items::{Catalog, DataError};
use mw_machine::press_line::PART_KEYS;
use mw_world::{BlockId, Registry};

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

/// 登记四种部件的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_press_line_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &PARTS)
}

/// 追加四种部件的物品和装配配方；配料须已在表里。
pub fn append_press_line(catalog: &mut Catalog) -> Result<(), DataError> {
    append(catalog, &PARTS)
}
