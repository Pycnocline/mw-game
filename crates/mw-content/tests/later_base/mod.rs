//! 后加的底座配方（斧、铲、钓竿与建筑方块）只给旧物品增加用途，核对旧表时略过。

const DIG_TOOLS: [&str; 2] = ["_axe", "_shovel"];
const BUILDING: [&str; 12] = [
    "fishing_rod",
    "plank_slab",
    "plank_stairs",
    "cobble_slab",
    "cobble_stairs",
    "stone_slab",
    "stone_stairs",
    "fence_wood",
    "fence_gate_wood",
    "ladder_wood",
    "stool",
    "lantern",
];

const COLORED: [&str; 3] = ["dye_", "cloth_", "carpet_"];

pub fn is_later_base(id: &str) -> bool {
    DIG_TOOLS.iter().any(|s| id.ends_with(s))
        || BUILDING.contains(&id)
        || COLORED.iter().any(|p| id.starts_with(p))
}
