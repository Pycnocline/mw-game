//! 家具、奖杯台、走道件与灯具：占位整格方块换成真实外形，名单与是否挡路在这里。
//!
//! 外形（盒子，1/32 格精度）由资源包的 `parts` 给出，碰撞与选中走主体盒子，所以桌椅、走道板是
//! 薄件而不是整格；贴墙的画框、铭牌与吸顶灯、小摆件不挡路。这些方块没有状态，也不追加编号。

/// 一个换了真实外形的方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shaped {
    /// 去掉 `base:` 的键。
    pub key: &'static str,
    /// 是否仍挡路：贴墙件、吸顶灯与小摆件为否。
    pub solid: bool,
}

const fn s(key: &'static str, solid: bool) -> Shaped {
    Shaped { key, solid }
}

/// 全部换形方块；顺序与 `tools/pack_furniture_blocks.py` 的 `SHAPED` 一致。
pub const SHAPED: [Shaped; 32] = [
    s("table", true),
    s("dining_table", true),
    s("feast_table", true),
    s("chair", true),
    s("cabinet", true),
    s("tool_rack", true),
    s("display_rack", true),
    s("desk_bell", false),
    s("picture_frame", false),
    s("display_frame", false),
    s("map_frame", false),
    s("trophy_plinth", true),
    s("trophy_plaque", false),
    s("catwalk", true),
    s("catwalk_iron", true),
    s("catwalk_steel", true),
    s("catwalk_titanium", true),
    s("catwalk_wood", true),
    s("catwalk_glass", true),
    s("catwalk_cable", true),
    s("catwalk_rail_iron", true),
    s("catwalk_rail_steel", true),
    s("catwalk_rail_titanium", true),
    s("catwalk_stair_iron", true),
    s("catwalk_stair_steel", true),
    s("catwalk_stair_titanium", true),
    s("floodlight", true),
    s("ceiling_lamp", false),
    s("lamp_post", true),
    s("strip_light", false),
    s("grow_lamp", false),
    s("uv_lamp", false),
];
