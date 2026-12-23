//! 大机器拆出来的工序段：方块、物品和配方（数量全部暂定）。哪台机器要哪几段在工厂宿主里定。

use crate::whole_machines::{parts, Entry, Topic};

/// 编号、名字和配料。
const STAGES: [Entry; 28] = [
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
    ("bulk_hopper", "并行熔炉加料塔", &parts(16, 6, 1)),
    ("bulk_tap", "并行熔炉出锭段", &parts(20, 8, 2)),
    ("press_pump", "压机液压站", &parts(24, 10, 4)),
    ("seed_loader", "压机装料段", &parts(20, 8, 4)),
    ("ring_injector", "束流注入段", &parts(24, 10, 4)),
    ("fuel_canner", "燃料封装段", &parts(20, 8, 4)),
    ("coolant_pump", "循环泵组", &parts(12, 6, 1)),
    ("drill_power", "钻机动力站", &parts(20, 8, 2)),
    ("drill_shaker", "岩屑振动筛", &parts(16, 6, 1)),
    ("breaker_bay", "断路器构架", &parts(14, 6, 1)),
    ("gas_breakers", "封闭式开关段", &parts(20, 8, 2)),
    ("cold_station", "低温制冷站", &parts(24, 10, 4)),
];

/// 登记用的一份，列在 [`crate::whole_machines`] 的总表里。
pub(crate) const TOPIC: Topic = Topic {
    machines: &STAGES,
    goods: &[],
};
