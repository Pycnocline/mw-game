//! Tier 1B 高塔与纵深地标专用方块表。
//!
//! 全部方块引用 `mw-worldgen::Palette` 或底座既有方块，缺失时确定性回退至底座材料；
//! 刻意不修改 [`crate::palette::EXTRA_BLOCKS`] 以保持已有预设与跨端摘要稳定。

use mw_world::BlockId;
use mw_worldgen::palette::Palette;

/// 高塔额外查表方块清单（仅供测试或完整注册表宿主按需补充，不进入 `EXTRA_BLOCKS`）。
pub const TOWER_EXTRA_BLOCKS: &[&str] = &[
    "base:iron_block",
    "base:copper_block",
    "base:cloth_blue",
    "base:cloth_red",
    "base:archive_shelf",
];

/// 五座 Tier 1B 高塔使用的底座方块编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowerMats {
    /// 基础石材。
    pub stone: BlockId,
    /// 圆石。
    pub cobble: BlockId,
    /// 深层岩。
    pub deep_stone: BlockId,
    /// 冷却玄武岩。
    pub cooled_basalt: BlockId,
    /// 木板。
    pub planks: BlockId,
    /// 原木。
    pub log: BlockId,
    /// 玻璃。
    pub glass: BlockId,
    /// 铁块（铸铁火盆台、锚链主段）。
    pub iron_block: BlockId,
    /// 铜块（观星穹顶残肋）。
    pub copper_block: BlockId,
    /// 煤块（烽火炭盆）。
    pub coal_block: BlockId,
    /// 蓝色彩布（浮空塔风帆）。
    pub cloth_blue: BlockId,
    /// 红色彩布（浮空塔风帆）。
    pub cloth_red: BlockId,
    /// 木栅栏。
    pub fence: BlockId,
    /// 木梯。
    pub ladder: BlockId,
    /// 活板门。
    pub hatch: BlockId,
    /// 床。
    pub bed: BlockId,
    /// 木桌。
    pub table: BlockId,
    /// 木椅。
    pub chair: BlockId,
    /// 普通宝箱。
    pub chest: BlockId,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块，仅撬开语义）。
    pub sealed_chest: BlockId,
    /// 可选档案书架（未定义时降级为 `planks` + `table`）。
    pub archive_shelf: Option<BlockId>,
    /// 篝火。
    pub campfire: BlockId,
    /// 灯笼。
    pub lantern: BlockId,
    /// 悬挂灯笼。
    pub lantern_hanging: BlockId,
    /// 地面火把。
    pub torch: BlockId,
    /// 石半砖。
    pub stone_slab: BlockId,
    /// 圆石半砖。
    pub cobble_slab: BlockId,
    /// 木板半砖。
    pub plank_slab: BlockId,
    /// 水源（冷却池）。
    pub water: BlockId,
    /// 熔岩源（密封在玻璃暗窗内）。
    pub lava: BlockId,
    /// 熔渣绽放特产（地热排汽尖塔壁面）。
    pub slag_bloom: BlockId,
    /// 铁矿石储块。
    pub ore_iron: BlockId,
    /// 镍矿石稀有储块。
    pub ore_nickel: BlockId,
    /// 硫矿石稀有储块。
    pub ore_sulfur: BlockId,
    /// 石英矿石稀有储块。
    pub ore_quartz: BlockId,
}

impl TowerMats {
    /// 从基础世界生成调色板与宿主查表闭包构造 [`TowerMats`]。
    pub fn from_lookup(
        base: &Palette,
        cobble: BlockId,
        planks: BlockId,
        lantern: BlockId,
        lookup: &impl Fn(&str) -> Option<BlockId>,
    ) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let chest = opt("base:chest", planks);
        let iron_block = opt("base:iron_block", base.decor.deep_stone);
        let copper_block = opt("base:copper_block", cobble);
        let ore_iron = base.ore_named("base:ore_iron").unwrap_or(iron_block);
        Self {
            stone: base.stone,
            cobble,
            deep_stone: base.decor.deep_stone,
            cooled_basalt: base.lava.basalt,
            planks,
            log: base.log,
            glass: opt("base:glass", base.decor.ice),
            iron_block,
            copper_block,
            coal_block: opt("base:coal_block", base.decor.deep_stone),
            cloth_blue: opt("base:cloth_blue", opt("base:cloth_white", base.snow)),
            cloth_red: opt("base:cloth_red", opt("base:cloth_orange", planks)),
            fence: opt("base:fence_wood", base.log),
            ladder: opt("base:ladder_wood", base.log),
            hatch: opt("base:hatch_wood", planks),
            bed: opt("base:bed", planks),
            table: opt("base:table", planks),
            chair: opt("base:chair", planks),
            chest,
            sealed_chest: base.outer.block("ruin_sealed_chest").unwrap_or(chest),
            archive_shelf: lookup("base:archive_shelf"),
            campfire: opt("base:campfire", lantern),
            lantern,
            lantern_hanging: opt("base:lantern_hanging", lantern),
            torch: opt("base:torch_floor", lantern),
            stone_slab: opt("base:stone_slab", base.stone),
            cobble_slab: opt("base:cobble_slab", cobble),
            plank_slab: opt("base:plank_slab", planks),
            water: base.water,
            lava: base.lava.source,
            slag_bloom: base
                .outer
                .block("specialty_far_slag_bloom")
                .unwrap_or(base.lava.source),
            ore_iron,
            ore_nickel: base.ore_named("base:ore_nickel").unwrap_or(iron_block),
            ore_sulfur: base.ore_named("base:ore_sulfur").unwrap_or(copper_block),
            ore_quartz: base.ore_named("base:ore_quartz").unwrap_or(base.stone),
        }
    }
}
