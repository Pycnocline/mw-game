//! 工业核心材料 4/9：锭。锭：1 份，熔炼的基本产物，晶体称晶块。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// ingot 一件含有的四分之一份数。
pub const INGOT_QUARTERS: u32 = 4;

/// 有锭形态的材料键，按登记册顺序。
pub const INGOT_MATERIALS: [&str; 24] = [
    "copper",
    "tin",
    "lead",
    "solder",
    "zinc",
    "bronze",
    "iron",
    "gold",
    "silver",
    "brass",
    "nickel",
    "steel",
    "aluminum",
    "stainless",
    "electrum",
    "nichrome",
    "platinum",
    "chromium",
    "uranium",
    "titanium",
    "tungsten",
    "quartz",
    "silicon",
    "glass",
];

/// 以晶体形式出现的材料（物品名为 `boule_<材料>`）。
pub const CRYSTALS: [&str; 3] = ["quartz", "silicon", "glass"];

/// 材料是否为晶体。
pub fn is_crystal(material: &str) -> bool {
    CRYSTALS.contains(&material)
}

/// 材料的物品 id；不属于本形态返回 `None`。
pub fn ingot_id(material: &str) -> Option<String> {
    INGOT_MATERIALS.contains(&material).then(|| {
        let name = if is_crystal(material) {
            "boule"
        } else {
            "ingot"
        };
        format!("base:{name}_{material}")
    })
}

/// 由物品 id 反查材料键。
pub fn ingot_material(id: &str) -> Option<&'static str> {
    INGOT_MATERIALS
        .iter()
        .copied()
        .find(|m| ingot_id(m).as_deref() == Some(id))
}

/// 若干锭（或晶块）含有的四分之一份数。
pub fn quarters_of(count: u32) -> u64 {
    u64::from(count) * u64::from(INGOT_QUARTERS)
}
