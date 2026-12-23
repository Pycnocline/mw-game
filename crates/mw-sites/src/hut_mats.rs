//! 小屋与前哨原型专用底座方块表。
//!
//! 所有方块均来自 `mw-worldgen::Palette` 或 `mw-sandbox` 基线方块，
//! 未在宿主注册表登记时确定性回退至底座方块。

use mw_world::BlockId;
use mw_worldgen::decor::Flora;
use mw_worldgen::palette::Palette;

/// 小屋与微型道路叙事点使用的底座方块编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HutMats {
    /// 梯子。
    pub ladder: BlockId,
    /// 活板门。
    pub hatch: BlockId,
    /// 木门下半部（关闭）。
    pub door_lower: BlockId,
    /// 木门上半部（关闭）。
    pub door_upper: BlockId,
    /// 木床。
    pub bed: BlockId,
    /// 木桌。
    pub table: BlockId,
    /// 木椅。
    pub chair: BlockId,
    /// 圆凳。
    pub stool: BlockId,
    /// 布帘。
    pub curtain: BlockId,
    /// 铸造床。
    pub casting_bed: BlockId,
    /// 悬挂灯笼。
    pub lantern_hanging: BlockId,
    /// 木板半砖。
    pub plank_slab: BlockId,
    /// 木板楼梯。
    pub plank_stairs: BlockId,
    /// 圆石半砖。
    pub cobble_slab: BlockId,
    /// 石头半砖。
    pub stone_slab: BlockId,
    /// 橙色布块。
    pub cloth_orange: BlockId,
    /// 白色布块。
    pub cloth_white: BlockId,
    /// 煤块。
    pub coal_block: BlockId,
    /// 淤泥（河床）。
    pub silt: BlockId,
    /// 粘土。
    pub clay: BlockId,
    /// 砂岩。
    pub sandstone: BlockId,
    /// 红沙。
    pub red_sand: BlockId,
    /// 积雪块。
    pub snow: BlockId,
    /// 永冻土。
    pub permafrost: BlockId,
    /// 水源。
    pub water: BlockId,
    /// 原木。
    pub log: BlockId,
    /// 棕蘑菇。
    pub shroom_brown: BlockId,
    /// 霜苔特产。
    pub frost_moss: BlockId,
    /// 铜矿石。
    pub ore_copper: BlockId,
    /// 铁矿石。
    pub ore_iron: BlockId,
    /// 煤矿石。
    pub ore_coal: BlockId,
}

impl HutMats {
    /// 从基础世界生成调色板与宿主查表闭包构造 [`HutMats`]。
    pub fn from_lookup(
        base: &Palette,
        cobble: BlockId,
        planks: BlockId,
        lantern: BlockId,
        lookup: &impl Fn(&str) -> Option<BlockId>,
    ) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let coal_block = opt("base:coal_block", base.decor.deep_stone);
        Self {
            ladder: opt("base:ladder_wood", base.log),
            hatch: opt("base:hatch_wood", planks),
            door_lower: opt("base:wooden_door_lower_closed", planks),
            door_upper: opt("base:wooden_door_upper_closed", planks),
            bed: opt("base:bed", planks),
            table: opt("base:table", planks),
            chair: opt("base:chair", planks),
            stool: opt("base:stool", planks),
            curtain: opt("base:curtain", planks),
            casting_bed: opt("base:casting_bed", cobble),
            lantern_hanging: opt("base:lantern_hanging", lantern),
            plank_slab: opt("base:plank_slab", planks),
            plank_stairs: opt("base:plank_stairs", planks),
            cobble_slab: opt("base:cobble_slab", cobble),
            stone_slab: opt("base:stone_slab", base.stone),
            cloth_orange: opt("base:cloth_orange", planks),
            cloth_white: opt("base:cloth_white", base.snow),
            coal_block,
            silt: base.decor.silt,
            clay: base.decor.clay,
            sandstone: base.decor.sandstone,
            red_sand: base.red_sand,
            snow: base.snow,
            permafrost: base.decor.permafrost,
            water: base.water,
            log: base.log,
            shroom_brown: base.decor.flora(Flora::ShroomBrown),
            frost_moss: base.specialty[2],
            ore_copper: base.ore_named("base:ore_copper").unwrap_or(base.stone),
            ore_iron: base.ore_named("base:ore_iron").unwrap_or(base.stone),
            ore_coal: base.ore_named("base:ore_coal").unwrap_or(coal_block),
        }
    }
}
