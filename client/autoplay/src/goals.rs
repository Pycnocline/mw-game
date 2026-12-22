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
    goal(
        "铁器",
        "发电机和电线",
        &[("generator", 1), ("cable", 8)],
        40,
    ),
    goal("铁器", "粉碎机", &[("crusher", 1)], 30),
];
