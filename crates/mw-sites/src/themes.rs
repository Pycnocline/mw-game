//! 语义材质令牌与 18 种生态族群主题表构建。

use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::decor::Flora;
use mw_worldgen::land::Species;
use mw_worldgen::palette::Palette;

/// 语义材质令牌，用于解耦结构几何与生态方块选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatToken {
    /// 空气（开挖或室内空腔）。
    Air,
    /// 主墙体。
    WallPrimary,
    /// 强调墙体或腰线。
    WallAccent,
    /// 地面与楼板。
    Floor,
    /// 屋顶。
    Roof,
    /// 立柱。
    Pillar,
    /// 梁木。
    Beam,
    /// 楼梯占位块（S1 使用实心替代表达，S2 接入朝向楼梯）。
    Stair,
    /// 半砖占位块。
    Slab,
    /// 栅栏或栏杆。
    Fence,
    /// 窗户。
    Window,
    /// 照明。
    Light,
    /// 装饰饰边。
    Trim,
    /// 碎石。
    Rubble,
    /// 苔藓与侵蚀石面。
    Moss,
    /// 码头或栈道木板。
    DockPlank,
    /// 遗迹封门或核心装饰块。
    DoorSeal,
}

/// 单个生态族群对应的完整语义材质方块映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeTheme {
    /// 主墙。
    pub wall_primary: BlockId,
    /// 强调墙。
    pub wall_accent: BlockId,
    /// 地板。
    pub floor: BlockId,
    /// 屋顶。
    pub roof: BlockId,
    /// 立柱。
    pub pillar: BlockId,
    /// 梁木。
    pub beam: BlockId,
    /// 照明。
    pub light: BlockId,
    /// 风化苔石。
    pub moss: BlockId,
    /// 碎石。
    pub rubble: BlockId,
}

/// 根据底座调色板与常用建筑块构造 18 种生态主题表（顺序同 `Biome::ALL`）。
pub(crate) fn build_themes(
    base: &Palette,
    cobble: BlockId,
    planks: BlockId,
    lantern: BlockId,
    torch: BlockId,
    campfire: BlockId,
) -> [BiomeTheme; 18] {
    let (log_birch, _) = base.land.wood(Species::Birch, (base.log, base.leaves));
    let (log_pine, _) = base.land.wood(Species::Pine, (base.log, base.leaves));
    let (log_steam, _) = base.land.wood(Species::Steam, (base.log, base.leaves));
    let (log_redwood, _) = base.land.wood(Species::Redwood, (base.log, base.leaves));

    let temperate = BiomeTheme {
        wall_primary: cobble,
        wall_accent: base.decor.limestone,
        floor: planks,
        roof: planks,
        pillar: log_birch,
        beam: base.log,
        light: lantern,
        moss: base.decor.moss_stone,
        rubble: cobble,
    };
    let boreal = BiomeTheme {
        wall_primary: cobble,
        wall_accent: base.decor.deep_stone,
        floor: planks,
        roof: log_pine,
        pillar: log_pine,
        beam: log_pine,
        light: campfire,
        moss: base.snow,
        rubble: base.stone,
    };
    let tundra = BiomeTheme {
        wall_primary: base.decor.permafrost,
        wall_accent: base.decor.deep_stone,
        floor: base.decor.deep_stone,
        roof: base.decor.ice,
        pillar: log_pine,
        beam: log_pine,
        light: lantern,
        moss: base.snow,
        rubble: base.decor.permafrost,
    };
    let arid = BiomeTheme {
        wall_primary: base.decor.sandstone,
        wall_accent: base.decor.clay,
        floor: base.decor.sandstone,
        roof: base.red_sand,
        pillar: base.log,
        beam: base.log,
        light: torch,
        moss: base.sand,
        rubble: base.decor.sandstone,
    };
    let humid = BiomeTheme {
        wall_primary: base.decor.moss_stone,
        wall_accent: cobble,
        floor: planks,
        roof: log_steam,
        pillar: log_steam,
        beam: base.log,
        light: base.decor.flora(Flora::GlowFern),
        moss: base.decor.moss_stone,
        rubble: base.decor.silt,
    };
    let highland = BiomeTheme {
        wall_primary: base.decor.limestone,
        wall_accent: base.stone,
        floor: planks,
        roof: log_redwood,
        pillar: log_redwood,
        beam: log_birch,
        light: lantern,
        moss: base.decor.moss_stone,
        rubble: base.stone,
    };

    Biome::ALL.map(|b| match b {
        Biome::Meadow | Biome::FlowerPlain | Biome::BirchForest | Biome::Grove => temperate,
        Biome::Taiga | Biome::SnowRidge => boreal,
        Biome::Tundra => tundra,
        Biome::Scrub | Biome::RedSand => arid,
        Biome::Wetland | Biome::Riverbank | Biome::Rainforest | Biome::SteamForest => humid,
        Biome::Highland
        | Biome::LavenderHills
        | Biome::Redwood
        | Biome::GoldenWood
        | Biome::GravelFlat => highland,
    })
}
