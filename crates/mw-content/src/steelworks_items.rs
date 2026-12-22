//! 足尺寸钢铁厂的五台设备：方块、物品和配方（数量全部暂定）。炼钢的工序归厂房那一侧。

use crate::whole_machine_items::{append, parts, register, Entry};
use mw_items::{Catalog, DataError};
use mw_world::{BlockId, Registry};

/// 编号、名字和配料。
const MACHINES: [Entry; 5] = [
    ("works_blast_furnace", "大型高炉", &parts(64, 24, 6)),
    ("works_hot_stoves", "大型热风炉组", &parts(48, 8, 3)),
    ("works_converter", "大型转炉", &parts(48, 24, 4)),
    ("works_slab_caster", "大型板坯连铸机", &parts(56, 32, 5)),
    ("works_coke_ovens", "大型焦炉组", &parts(48, 16, 3)),
];

/// 登记五台设备的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_steelworks_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &MACHINES)
}

/// 追加五台设备的物品和装配配方；配料须已在表里。
pub fn append_steelworks(catalog: &mut Catalog) -> Result<(), DataError> {
    append(catalog, &MACHINES)
}
