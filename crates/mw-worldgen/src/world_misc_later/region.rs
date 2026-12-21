//! 外域地貌带地表与特产采集物的档位，以及熔渣池。

/// 外域地表方块的档位：近外域 1、远外域 2、深外域 3。
pub fn surface_tier(id: &str) -> Option<u8> {
    match id {
        "base:region_surface_near_spore" | "base:region_surface_near_rime" => Some(1),
        "base:region_surface_far_ash" | "base:region_surface_far_slag" => Some(2),
        "base:region_surface_deep_glow" => Some(3),
        _ => None,
    }
}

/// 外域特产采集物的暂定档位：近 1、远 2、深 3、浮礁 4（共 1 至 4）。
pub fn specialty_tier(id: &str) -> Option<u8> {
    match id {
        "base:item_specialty_near_spore" | "base:item_specialty_near_rime" => Some(1),
        "base:item_specialty_far_ash" | "base:item_specialty_far_slag" => Some(2),
        "base:item_specialty_deep_glow" => Some(3),
        "base:item_specialty_reef_crystal"
        | "base:item_specialty_reef_slag"
        | "base:item_specialty_reef_tundra" => Some(4),
        _ => None,
    }
}

/// 地表方块与特产成对：由地表键 `region_surface_X` 得到对应特产键 `item_specialty_X`。
pub fn paired_specialty(surface: &str) -> Option<String> {
    surface
        .strip_prefix("base:region_surface_")
        .map(|s| format!("base:item_specialty_{s}"))
}

/// 熔渣池的作用：不致伤，阻挡放置与通行，可作热工原料取样点。
pub const SLAG_POOL_HURTS: bool = false;
/// 熔渣池是否阻挡放置与通行。
pub const SLAG_POOL_BLOCKS: bool = true;
