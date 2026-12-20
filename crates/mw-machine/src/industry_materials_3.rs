//! 工业核心材料 3/9：碎粉。碎粉：1/4 份，4 份可直接合成 1 份粉。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// fines 一件含有的四分之一份数。
pub const FINES_QUARTERS: u32 = 1;

/// 有碎粉形态的材料键，按登记册顺序。
pub const FINES_MATERIALS: [&str; 30] = [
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
    "glass",
    "coal",
    "sulfur",
    "stone",
    "clay",
    "plastic",
    "rubber",
    "resin",
];

/// 材料的 fines 物品 id；不属于本形态返回 `None`。
pub fn fines_id(material: &str) -> Option<String> {
    FINES_MATERIALS
        .contains(&material)
        .then(|| format!("base:fines_{material}"))
}

/// 由物品 id 反查材料键。
pub fn fines_material(id: &str) -> Option<&'static str> {
    FINES_MATERIALS
        .iter()
        .copied()
        .find(|m| fines_id(m).as_deref() == Some(id))
}

/// 碎粉直接合成粉：每 4 份得 1 份粉，返回（粉件数，剩余碎粉）。
pub fn combine(fines: u32) -> (u32, u32) {
    (fines / 4, fines % 4)
}
