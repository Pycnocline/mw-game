//! 宿主注入方块调色板与可选扩展槽位。
//!
//! 结构蓝图只引用 [`MatToken`]，不硬编码具体方块编号；
//! `mw-circuit` 信号元件与 `EXTENDED = 2` 洞穴方块通过可选字段注入，默认 `None` 并确定性回退。

use crate::themes::build_themes;
pub use crate::themes::{BiomeTheme, MatToken};
pub use crate::weather::WeatherMats;
use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::below;
use mw_worldgen::palette::Palette;

/// 所有不在 `mw-worldgen::Palette` 中注册、需要宿主按名称登记并查表的底座方块。
pub const EXTRA_BLOCKS: &[&str] = &[
    "base:planks",
    "base:cobble",
    "base:glass",
    "base:lantern",
    "base:torch_floor",
    "base:fence_wood",
    "base:plank_slab",
    "base:plank_stairs",
    "base:cobble_slab",
    "base:cobble_stairs",
    "base:stone_slab",
    "base:stone_stairs",
    "base:ladder_wood",
    "base:wooden_door_lower_closed",
    "base:wooden_door_upper_closed",
    "base:bed",
    "base:bed_head",
    "base:workbench",
    "base:furnace",
    "base:chest",
    "base:campfire",
    "base:bronze_bell",
    "base:table",
    "base:chair",
    "base:stool",
    "base:curtain",
    "base:coal_block",
    "base:snow_layer",
    "base:hatch_wood",
    "base:casting_bed",
    "base:cloth_orange",
    "base:cloth_white",
    "base:lantern_hanging",
];

/// 来自 `mw-worldgen/src/outer.rs` 的不可破坏契约方块（不带 `base:` 前缀）。
///
/// 任何谜题与可改造安全屋设计均不得假设玩家可挖掘这些方块；
/// `ruin_sealed_chest` 仅通过撬开语义转为 `base:chest`。
pub const UNBREAKABLE_CONTRACT_BLOCKS: [&str; 5] = [
    "realm_seal_stone",
    "realm_gate_frame",
    "realm_gate_core",
    "ruin_sealed_chest",
    "ruin_sealed_archive",
];

/// 可选 `mw-circuit` 信号元件调色板（默认 `None`，不引入包依赖）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignalPalette {
    /// 拉杆。
    pub lever: Option<BlockId>,
    /// 压力板。
    pub pressure_plate: Option<BlockId>,
    /// 信号灯。
    pub signal_lamp: Option<BlockId>,
}

/// 可选 `EXTENDED = 2`（`late_terrain`）洞穴方块调色板（默认 `None`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LateCavePalette {
    /// 洞穴苔藓。
    pub cave_moss: Option<BlockId>,
    /// 发光菇。
    pub glow_mushroom: Option<BlockId>,
    /// 洞晶。
    pub cave_crystal: Option<BlockId>,
    /// 石笋。
    pub stalagmite: Option<BlockId>,
    /// 钟乳石。
    pub stalactite: Option<BlockId>,
}

/// 宿主构建并传入 `SiteStage` 的完整方块调色板。
#[derive(Clone, Debug)]
pub struct BlockPalette {
    /// 空气。
    pub air: BlockId,
    /// 基础石材。
    pub stone: BlockId,
    /// 圆石。
    pub cobble: BlockId,
    /// 木板。
    pub planks: BlockId,
    /// 玻璃。
    pub glass: BlockId,
    /// 灯笼。
    pub lantern: BlockId,
    /// 地面火把。
    pub torch: BlockId,
    /// 木栅栏。
    pub fence: BlockId,
    /// 篝火。
    pub campfire: BlockId,
    /// 青铜钟。
    pub bell: BlockId,
    /// 工作台。
    pub workbench: BlockId,
    /// 熔炉。
    pub furnace: BlockId,
    /// 普通箱子。
    pub chest: BlockId,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块）。
    pub sealed_chest: BlockId,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    pub sealed_archive: BlockId,
    /// 积雪薄层。
    pub snow_layer: BlockId,
    /// 可选 `mw-circuit` 信号元件（默认 `None`）。
    pub signals: Option<SignalPalette>,
    /// 可选 `late_terrain` 洞穴方块（默认 `None`）。
    pub late_cave: Option<LateCavePalette>,
    /// 风化与安全检查所用环境方块表。
    pub env: WeatherMats,
    /// 小屋与微型道路叙事点专用方块表。
    pub huts: crate::hut_mats::HutMats,
    /// Tier 1B 高塔与纵深地标专用方块表。
    pub towers: crate::tower_mats::TowerMats,
    /// Tier 1A 五类生态适应村庄专用方块表。
    pub villages: crate::village_mats::VillageMats,
    /// 18 种生态的材质主题，下标与 `Biome::ALL` 一一对应。
    themes: [BiomeTheme; 18],
    /// 遗迹砖（供地牢/遗迹主题覆写）。
    pub ruin_brick: BlockId,
    /// 裂纹遗迹砖（供纯底座回退）。
    pub ruin_brick_cracked: BlockId,
    /// 遗迹地砖。
    pub ruin_floor: BlockId,
    /// 遗迹石柱。
    pub ruin_pillar: BlockId,
    /// 遗迹封门。
    pub ruin_door: BlockId,
}

impl BlockPalette {
    /// 从世界生成基础调色板与宿主查表闭包构造 [`BlockPalette`]。
    ///
    /// 若某个可选扩展方块未注册，将确定性回退到基础调色板中的对应方块。
    pub fn from_lookup(base: &Palette, lookup: impl Fn(&str) -> Option<BlockId>) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let cobble = opt("base:cobble", base.stone);
        let planks = opt("base:planks", base.log);
        let glass = opt("base:glass", base.decor.ice);
        let ruin_brick = base.outer.block("ruin_brick").unwrap_or(base.stone);
        let ruin_brick_cracked = base.outer.block("ruin_brick_cracked").unwrap_or(cobble);
        let ruin_floor = base
            .outer
            .block("ruin_floor")
            .unwrap_or(base.decor.deep_stone);
        let ruin_pillar = base
            .outer
            .block("ruin_pillar")
            .unwrap_or(base.decor.deep_stone);
        let ruin_door = base.outer.block("ruin_door_t1").unwrap_or(planks);
        let lantern = opt("base:lantern", ruin_door);
        let torch = opt("base:torch_floor", lantern);
        let fence = opt("base:fence_wood", base.log);
        let campfire = opt("base:campfire", lantern);
        let bell = opt("base:bronze_bell", lantern);
        let workbench = opt("base:workbench", planks);
        let furnace = opt("base:furnace", cobble);
        let chest = opt("base:chest", planks);
        let sealed_chest = base.outer.block("ruin_sealed_chest").unwrap_or(chest);
        let sealed_archive = base
            .outer
            .block("ruin_sealed_archive")
            .unwrap_or(base.decor.deep_stone);
        let snow_layer = opt("base:snow_layer", base.snow);
        let env = WeatherMats::from_lookup(base, &lookup);
        let huts = crate::hut_mats::HutMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let towers =
            crate::tower_mats::TowerMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let villages = crate::village_mats::VillageMats::from_lookup(
            base,
            cobble,
            huts.bed,
            huts.cloth_white,
            &lookup,
        );
        let themes = build_themes(base, cobble, planks, lantern, torch, campfire);
        Self {
            air: base.air,
            stone: base.stone,
            cobble,
            planks,
            glass,
            lantern,
            torch,
            fence,
            campfire,
            bell,
            workbench,
            furnace,
            chest,
            sealed_chest,
            sealed_archive,
            snow_layer,
            signals: None,
            late_cave: None,
            env,
            huts,
            towers,
            villages,
            themes,
            ruin_brick,
            ruin_brick_cracked,
            ruin_floor,
            ruin_pillar,
            ruin_door,
        }
    }

    /// 注入可选 `late_terrain` 洞穴叠加方块表。
    pub fn with_late_cave(mut self, late: LateCavePalette) -> Self {
        self.late_cave = Some(late);
        self
    }

    /// 取得地下潮湿面苔藓方块（注入 `cave_moss` 时优先叠加）。
    pub fn damp_underground_moss(&self, biome: Biome) -> BlockId {
        self.late_cave
            .and_then(|c| c.cave_moss)
            .unwrap_or_else(|| self.theme(biome).moss)
    }

    /// 取得地下点缀植物（无 `late_terrain` 注入时纯底座回退）。
    pub fn underground_flora(&self, hash: u64) -> BlockId {
        match below(hash, 3) {
            0 => self
                .late_cave
                .and_then(|c| c.glow_mushroom)
                .unwrap_or(self.env.glow_fern),
            1 => self
                .late_cave
                .and_then(|c| c.cave_crystal)
                .unwrap_or(self.env.deep_glow_lichen),
            _ => self.env.spore_bulb,
        }
    }

    /// 取得指定生态对应的主题映射。
    pub fn theme(&self, biome: Biome) -> BiomeTheme {
        let idx = Biome::ALL.iter().position(|&b| b == biome).unwrap_or(0);
        self.themes[idx]
    }

    /// 将语义材质令牌解析为实际方块编号。
    pub fn resolve(&self, biome: Biome, token: MatToken) -> BlockId {
        let t = self.theme(biome);
        match token {
            MatToken::Air => self.air,
            MatToken::WallPrimary => t.wall_primary,
            MatToken::WallAccent => t.wall_accent,
            MatToken::Floor => t.floor,
            MatToken::Roof => t.roof,
            MatToken::Pillar => t.pillar,
            MatToken::Beam => t.beam,
            MatToken::Stair => t.wall_accent,
            MatToken::Slab => t.floor,
            MatToken::Fence => self.fence,
            MatToken::Window => self.glass,
            MatToken::Light => t.light,
            MatToken::Trim => t.wall_accent,
            MatToken::Rubble => t.rubble,
            MatToken::Moss => self.late_cave.and_then(|c| c.cave_moss).unwrap_or(t.moss),
            MatToken::DockPlank => self.planks,
            MatToken::DoorSeal => self.ruin_door,
        }
    }
}
