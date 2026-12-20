//! 工业核心材料 2/9：粉。粉：1 份（4 个四分之一份），粉碎与合成的基本形态。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// powder 一件含有的四分之一份数。
pub const POWDER_QUARTERS: u32 = 4;

/// 有粉形态的材料键，按登记册顺序。
pub const POWDER_MATERIALS: [&str; 31] = [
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
    "coal",
    "sulfur",
    "stone",
    "clay",
    "plastic",
    "rubber",
    "resin",
];

/// 材料的 powder 物品 id；不属于本形态返回 `None`。
pub fn powder_id(material: &str) -> Option<String> {
    POWDER_MATERIALS
        .contains(&material)
        .then(|| format!("base:powder_{material}"))
}

/// 由物品 id 反查材料键。
pub fn powder_material(id: &str) -> Option<&'static str> {
    POWDER_MATERIALS
        .iter()
        .copied()
        .find(|m| powder_id(m).as_deref() == Some(id))
}

/// 总份额（四分之一份）中可整份得到的粉件数。
pub fn whole_powder(quarters: u64) -> u64 {
    quarters / u64::from(POWDER_QUARTERS)
}
