//! 工业核心材料 7/9：齿轮与管。齿轮 3 份、管 2 份，成型机产物。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// gear 一件含有的四分之一份数。
pub const GEAR_QUARTERS: u32 = 12;

/// 有齿轮与管形态的材料键，按登记册顺序。
pub const GEAR_MATERIALS: [&str; 21] = [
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
];

/// 材料的 gear 物品 id；不属于本形态返回 `None`。
pub fn gear_id(material: &str) -> Option<String> {
    GEAR_MATERIALS
        .contains(&material)
        .then(|| format!("base:gear_{material}"))
}

/// 由物品 id 反查材料键。
pub fn gear_material(id: &str) -> Option<&'static str> {
    GEAR_MATERIALS
        .iter()
        .copied()
        .find(|m| gear_id(m).as_deref() == Some(id))
}

/// tube 一件含有的四分之一份数。
pub const TUBE_QUARTERS: u32 = 8;

/// 有齿轮与管形态的材料键，按登记册顺序。
pub const TUBE_MATERIALS: [&str; 24] = [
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
    "plastic",
    "rubber",
    "resin",
];

/// 材料的 tube 物品 id；不属于本形态返回 `None`。
pub fn tube_id(material: &str) -> Option<String> {
    TUBE_MATERIALS
        .contains(&material)
        .then(|| format!("base:tube_{material}"))
}

/// 由物品 id 反查材料键。
pub fn tube_material(id: &str) -> Option<&'static str> {
    TUBE_MATERIALS
        .iter()
        .copied()
        .find(|m| tube_id(m).as_deref() == Some(id))
}

/// 成型机造齿轮：3 锭成 1 齿轮，返回（齿轮数，剩余锭）。
pub fn gears_from(ingots: u32) -> (u32, u32) {
    (ingots / 3, ingots % 3)
}

/// 成型机造管：2 锭成 1 管，返回（管数，剩余锭）。
pub fn tubes_from(ingots: u32) -> (u32, u32) {
    (ingots / 2, ingots % 2)
}
