//! 工业核心材料 6/9：杆与线。杆、线：各 1/2 份，车床与拉丝机产物。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// rod 一件含有的四分之一份数。
pub const ROD_QUARTERS: u32 = 2;

/// 有杆与线形态的材料键，按登记册顺序。
pub const ROD_MATERIALS: [&str; 24] = [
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

/// 材料的 rod 物品 id；不属于本形态返回 `None`。
pub fn rod_id(material: &str) -> Option<String> {
    ROD_MATERIALS
        .contains(&material)
        .then(|| format!("base:rod_{material}"))
}

/// 由物品 id 反查材料键。
pub fn rod_material(id: &str) -> Option<&'static str> {
    ROD_MATERIALS
        .iter()
        .copied()
        .find(|m| rod_id(m).as_deref() == Some(id))
}

/// wire 一件含有的四分之一份数。
pub const WIRE_QUARTERS: u32 = 2;

/// 有杆与线形态的材料键，按登记册顺序。
pub const WIRE_MATERIALS: [&str; 21] = [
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

/// 材料的 wire 物品 id；不属于本形态返回 `None`。
pub fn wire_id(material: &str) -> Option<String> {
    WIRE_MATERIALS
        .contains(&material)
        .then(|| format!("base:wire_{material}"))
}

/// 由物品 id 反查材料键。
pub fn wire_material(id: &str) -> Option<&'static str> {
    WIRE_MATERIALS
        .iter()
        .copied()
        .find(|m| wire_id(m).as_deref() == Some(id))
}

/// 车床：1 锭车成 2 杆，无损；溢出返回 `None`。
pub fn lathe(ingots: u32) -> Option<u32> {
    ingots.checked_mul(2)
}

/// 拉丝机：1 杆拉成 1 线，无损。
pub fn draw(rods: u32) -> u32 {
    rods
}
