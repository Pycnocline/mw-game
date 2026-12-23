//! Tier 1A 五类生态适应村庄原型专用底座方块表。
//!
//! 所有方块均来自 `mw-worldgen::Palette` 或既有底座清单，缺失时确定性回退，
//! 不修改 `EXTRA_BLOCKS`、不新增方块注册 ID。

use mw_world::BlockId;
use mw_worldgen::decor::Flora;
use mw_worldgen::palette::Palette;

/// 五类村庄原型共用的底座方块编号集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VillageMats {
    /// 床头块（`base:bed_head`，与 `base:bed` 配对构成两格床）。
    pub bed_head: BlockId,
    /// 石质楼梯（`base:stone_stairs`）。
    pub stone_stairs: BlockId,
    /// 圆石楼梯（`base:cobble_stairs`）。
    pub cobble_stairs: BlockId,
    /// 蓝色彩布（`base:cloth_blue`，缺失回退 `cloth_white`）。
    pub cloth_blue: BlockId,
    /// 泥土（农圃基床）。
    pub dirt: BlockId,
    /// 草皮（绿洲绿荫圈）。
    pub grass: BlockId,
    /// 金黄野花（农圃与绿洲点缀）。
    pub bloom_gold: BlockId,
    /// 蓝野花。
    pub flower_blue: BlockId,
    /// 白野花。
    pub bloom_white: BlockId,
    /// 树叶（绿洲树荫）。
    pub leaves: BlockId,
    /// 深层岩（悬崖夯筑墙基）。
    pub deep_stone: BlockId,
}

impl VillageMats {
    /// 从世界生成基础调色板与宿主查表闭包构造 [`VillageMats`]。
    pub fn from_lookup(
        base: &Palette,
        cobble: BlockId,
        bed: BlockId,
        cloth_white: BlockId,
        lookup: &impl Fn(&str) -> Option<BlockId>,
    ) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let stone_slab = opt("base:stone_slab", base.stone);
        let cobble_slab = opt("base:cobble_slab", cobble);
        Self {
            bed_head: opt("base:bed_head", bed),
            stone_stairs: opt("base:stone_stairs", stone_slab),
            cobble_stairs: opt("base:cobble_stairs", cobble_slab),
            cloth_blue: opt("base:cloth_blue", cloth_white),
            dirt: base.dirt,
            grass: base.grass,
            bloom_gold: base.decor.flora(Flora::BloomGold),
            flower_blue: base.decor.flora(Flora::BloomBlue),
            bloom_white: base.decor.flora(Flora::BloomWhite),
            leaves: base.leaves,
            deep_stone: base.decor.deep_stone,
        }
    }
}
