//! 物品与配方清单，按主题分文件。加物品只改所属主题的那一个文件，不用改任何数量。
//!
//! 每个文件有三段：`items` 是物品，`recipes` 是配方，`sources` 写明没有配方的物品从哪里来。

macro_rules! themes {
    ($($name:literal)*) => {
        &[$(($name, include_str!(concat!("../data/themes/", $name, ".json")))),*]
    };
}

/// 各主题的名称与文件内容。按这里的顺序合并并分配编号；新主题接在末尾。
pub const THEMES: &[(&str, &str)] = themes! {
    "basics"
    "wild"
    "home"
    "biome"
    "storage"
    "tools"
    "blast"
    "automation"
    "transport"
    "fishing"
    "signal"
    "camp"
    "building"
    "casting"
    "village"
    "glass"
    "armor"
    "flora"
    "ice"
    "enchant"
};
