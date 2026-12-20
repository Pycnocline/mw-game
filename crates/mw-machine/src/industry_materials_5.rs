//! 工业核心材料 5/9：板。板：1 份，压板机产物，晶体称切片。
//!
//! 份额以四分之一份计，全部为整数运算，与游戏时间无关。

/// plate 一件含有的四分之一份数。
pub const PLATE_QUARTERS: u32 = 4;

/// 有板形态的材料键，按登记册顺序。
pub const PLATE_MATERIALS: [&str; 27] = [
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
    "plastic",
    "rubber",
    "resin",
];

/// 以晶体形式出现的材料（物品名为 `slice_<材料>`）。
pub const CRYSTALS: [&str; 3] = ["quartz", "silicon", "glass"];

/// 材料是否为晶体。
pub fn is_crystal(material: &str) -> bool {
    CRYSTALS.contains(&material)
}

/// 材料的物品 id；不属于本形态返回 `None`。
pub fn plate_id(material: &str) -> Option<String> {
    PLATE_MATERIALS.contains(&material).then(|| {
        let name = if is_crystal(material) {
            "slice"
        } else {
            "plate"
        };
        format!("base:{name}_{material}")
    })
}

/// 由物品 id 反查材料键。
pub fn plate_material(id: &str) -> Option<&'static str> {
    PLATE_MATERIALS
        .iter()
        .copied()
        .find(|m| plate_id(m).as_deref() == Some(id))
}

/// 压板机：每个锭（晶块）压成 1 块板（切片），无损。
pub fn press(ingots: u32) -> u32 {
    ingots
}
