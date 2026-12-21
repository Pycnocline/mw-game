//! 法阵与仪式组（二）：采集基料、浓缩修饰、装饰方块与法阵判定。
//! 只写登记册说明列给出的数值；本模块不依赖同包其他新增模块。纯整数。

use crate::RiteError;

/// 采集基料标识，占 2 点。
pub const FORAGE_BASE: &str = "base:brew_base_forage";
/// 采集基料占用的熬釜点数。
pub const FORAGE_POINTS: u32 = 2;
/// 浓缩修饰标识（提议）。
pub const CONCENTRATE_MOD: &str = "base:brew_mod_concentrate";
/// 浓缩修饰占用的熬釜点数（提议）。
pub const CONCENTRATE_POINTS: u32 = 2;
/// 熬釜容量（点），与 [`crate::add_mod`] 的上限一致。
pub const CAULDRON_POINTS: u32 = 6;
/// 药草束标识：熬釜基料的原料。
pub const HERB_BUNDLE: &str = "base:herb_bundle";
/// 法阵判定只认的刻线方块。
pub const CIRCLE_MARK: &str = "base:ritual_circle_mark";

/// 基料物品对应的药剂：巧手、采集。
pub const POTIONS: [(&str, &str); 2] = [
    ("base:brew_base_deft", "base:potion_deft"),
    (FORAGE_BASE, "base:potion_forage"),
];

/// 本组十二种纯装饰方块。
pub const DECOR: [&str; 12] = [
    "base:deco_stone_brick",
    "base:deco_glass",
    "base:deco_lamp",
    "base:deco_pillar",
    "base:deco_floor",
    "base:deco_banner",
    "base:deco_slab",
    "base:deco_stairs",
    "base:deco_wall",
    "base:deco_chandelier",
    "base:deco_glyph_floor",
    "base:deco_crystal_lamp",
];

/// 基料对应的药剂标识，未登记返回 `None`。
pub fn potion_of(base_id: &str) -> Option<&'static str> {
    POTIONS.iter().find(|(b, _)| *b == base_id).map(|(_, p)| *p)
}

/// 采集药剂生效时的手工采集耗时：−20%，向上取整。
pub fn forage_gather_ms(base_ms: u64) -> u64 {
    (base_ms * 80).div_ceil(100)
}

/// 加入浓缩修饰：占 2 点，超出熬釜容量拒绝，返回新的占用点数。
pub fn add_concentrate(used: u32) -> Result<u32, RiteError> {
    used.checked_add(CONCENTRATE_POINTS)
        .filter(|&n| n <= CAULDRON_POINTS)
        .ok_or(RiteError::NoCapacity)
}

/// 熬釜一次出瓶数：默认 1 瓶；带浓缩修饰出 2 瓶，叠加不再增加（提议）。
pub fn bottles(concentrates: u32) -> u32 {
    if concentrates > 0 {
        2
    } else {
        1
    }
}

/// 方块是否参与法阵判定：只有法阵刻线，装饰方块（含刻纹地面）都不算。
pub fn counts_for_circle(block_id: &str) -> bool {
    block_id == CIRCLE_MARK
}

/// 是否本组的纯装饰方块。
pub fn is_decor(id: &str) -> bool {
    DECOR.contains(&id)
}
