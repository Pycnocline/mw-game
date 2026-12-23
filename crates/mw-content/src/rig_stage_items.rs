//! 大机器拆出来的工序段：方块、物品和配方（数量全部暂定）。哪台机器要哪几段在工厂宿主里定。

use crate::whole_machine_items::{append, parts, register, Entry};
use mw_items::{Catalog, DataError};
use mw_world::{BlockId, Registry};

/// 编号、名字和配料。
const STAGES: [Entry; 16] = [
    ("cast_moulder", "砂型造型机", &parts(12, 6, 1)),
    ("cast_cooler", "铸型冷却隧道", &parts(10, 4, 1)),
    ("cast_shaker", "落砂开箱机", &parts(12, 6, 1)),
    ("melt_teemer", "钢水浇注位", &parts(14, 6, 1)),
    ("vacuum_pumps", "真空泵组", &parts(8, 4, 1)),
    ("grind_feeder", "磨机上料塔", &parts(10, 4, 1)),
    ("grind_cyclone", "水力旋流器组", &parts(14, 4, 1)),
    ("tool_magazine", "刀库", &parts(8, 8, 2)),
    ("rod_payoff", "盘条放线架", &parts(6, 4, 1)),
    ("rod_spooler", "退火收线段", &parts(12, 6, 1)),
    ("strip_uncoiler", "钢带开卷机", &parts(8, 6, 1)),
    ("weld_cooler", "焊管冷却段", &parts(6, 2, 1)),
    ("weld_saw", "飞锯切断段", &parts(12, 6, 1)),
    ("slurry_tank", "调浆搅拌槽", &parts(10, 4, 1)),
    ("scrap_conveyor", "废料上料带", &parts(12, 6, 1)),
    ("scrap_sorter", "废料分选段", &parts(20, 8, 2)),
];

/// 登记这些工序段的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_rig_stage_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &STAGES)
}

/// 追加这些工序段的物品和装配配方；配料须已在表里。
pub fn append_rig_stages(catalog: &mut Catalog) -> Result<(), DataError> {
    append(catalog, &STAGES)
}
