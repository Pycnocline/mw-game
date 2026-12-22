//! 小模型方块：树苗、地毯、按钮、拉杆、压力板。形状由资源包给出，都不挡路、不挡视线。
//! 名单与 `tools/pack_small_models.py` 一致。

/// 全部小模型方块的键（不带 `base:`）。
pub const SMALL: [&str; 17] = [
    "sapling_oak",
    "sapling_birch",
    "sapling_pine",
    "sapling_steam",
    "carpet_white",
    "carpet_black",
    "carpet_red",
    "carpet_orange",
    "carpet_yellow",
    "carpet_green",
    "carpet_blue",
    "carpet_purple",
    "button",
    "lever",
    "wireless_lever",
    "pressure_plate_wood",
    "pressure_plate_steel",
];

/// 名称（带或不带 `base:`）是不是小模型方块。
pub fn is_small(name: &str) -> bool {
    SMALL.contains(&name.strip_prefix("base:").unwrap_or(name))
}
