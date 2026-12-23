//! 足尺寸钢铁厂的组件：方块、物品和配方（数量全部暂定）。炼钢的工序归厂房那一侧。

use crate::whole_machine_items::{append, parts, register, Entry};
use mw_items::{Catalog, DataError};
use mw_world::{BlockId, Registry};

/// 编号、名字和配料。每一件都单独放、单独拆。
const MACHINES: [Entry; 10] = [
    ("works_blast_furnace", "大型高炉炉体", &parts(40, 12, 3)),
    ("works_skip_hoist", "高炉上料斜桥", &parts(20, 14, 2)),
    ("works_casting_house", "高炉出铁场", &parts(20, 4, 1)),
    ("works_dust_catcher", "高炉除尘器", &parts(16, 6, 1)),
    ("works_hot_stove", "大型热风炉", &parts(16, 4, 1)),
    ("works_converter", "大型转炉", &parts(40, 20, 3)),
    ("works_ladle_furnace", "钢包精炼炉", &parts(24, 12, 2)),
    ("works_slab_caster", "板坯连铸浇注段", &parts(40, 20, 3)),
    ("works_slab_cutter", "板坯火焰切割段", &parts(24, 16, 2)),
    ("works_coke_oven", "焦炉段", &parts(18, 6, 1)),
];

/// 登记这些组件的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_steelworks_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &MACHINES)
}

/// 追加这些组件的物品和装配配方；配料须已在表里。
pub fn append_steelworks(catalog: &mut Catalog) -> Result<(), DataError> {
    append(catalog, &MACHINES)
}
