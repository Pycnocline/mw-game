//! 要依次做到的里程碑，按时代排。每条给出要拿到的东西和件数。

/// 一个里程碑。
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    /// 时代。
    pub era: &'static str,
    /// 名字。
    pub name: &'static str,
    /// 要拿到手的物品与件数。
    pub items: &'static [(&'static str, u32)],
    /// 游戏时间上限，分钟。
    pub minutes: u32,
}

const fn goal(
    era: &'static str,
    name: &'static str,
    items: &'static [(&'static str, u32)],
    minutes: u32,
) -> Goal {
    Goal {
        era,
        name,
        items,
        minutes,
    }
}

/// 全部里程碑。
pub const GOALS: &[Goal] = &[
    goal("石器", "工作台", &[("workbench", 1)], 10),
    goal(
        "石器",
        "木镐和木斧",
        &[("wooden_pick", 1), ("wooden_axe", 1)],
        10,
    ),
    goal("石器", "木剑和床", &[("wooden_sword", 1), ("bed", 1)], 15),
    goal("石器", "熔炉", &[("furnace", 1)], 10),
    goal("石器", "火把", &[("torch", 8)], 20),
    goal("青铜", "铜锭", &[("copper_ingot", 3)], 30),
    goal("青铜", "铜镐", &[("copper_pick", 1)], 15),
    goal("青铜", "锡矿", &[("tin_ore", 4)], 40),
    goal("青铜", "青铜工具", &[("bronze_pick", 1)], 30),
    goal("青铜", "青铜锭", &[("ingot_bronze", 8)], 30),
    goal("铁器", "铁锭", &[("iron_ingot", 8)], 40),
    goal("铁器", "铁镐", &[("iron_pick", 1)], 15),
    goal("铁器", "桶和漏斗", &[("bucket", 1), ("hopper", 1)], 20),
    goal("铁器", "风机", &[("wind_hub", 1)], 20),
    goal("铁器", "粉碎机", &[("crusher", 1)], 30),
    goal("铁器", "铁粉", &[("iron_dust", 4)], 30),
    goal("蒸汽", "铁板", &[("iron_plate", 4)], 30),
    goal("蒸汽", "组装机", &[("assembler", 1)], 30),
    goal("蒸汽", "合金炉", &[("alloyer_t1", 1)], 60),
    goal("蒸汽", "黄铜锭", &[("ingot_brass", 4)], 60),
    goal("蒸汽", "发电机", &[("generator", 1)], 60),
    goal("蒸汽", "一档电缆", &[("cable_t1", 2)], 40),
    goal(
        "蒸汽",
        "熔化机和铸造机",
        &[("melter_t2", 1), ("caster_t2", 1)],
        90,
    ),
    goal("电气", "二级发电机", &[("generator_t2", 1)], 180),
    goal("电气", "二档机壳", &[("casing_t2", 1)], 180),
    goal("电气", "三档机壳", &[("casing_t3", 1)], 180),
    goal("电气", "电解机", &[("electrolyzer_t3", 1)], 180),
    goal("电气", "铝板", &[("plate_aluminum", 4)], 180),
    goal("电气", "电池", &[("battery", 1)], 180),
];
