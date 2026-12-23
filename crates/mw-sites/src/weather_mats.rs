//! 风化与安全检查所用基础方块集合。

use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::decor::Flora;
use mw_worldgen::hash::below;
use mw_worldgen::palette::Palette;

/// 风化与生态侵蚀所用基础方块集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherMats {
    /// 石灰岩。
    pub limestone: BlockId,
    /// 砂岩。
    pub sandstone: BlockId,
    /// 深层岩。
    pub deep_stone: BlockId,
    /// 苔石。
    pub moss_stone: BlockId,
    /// 永冻土。
    pub permafrost: BlockId,
    /// 冷却玄武岩。
    pub cooled_basalt: BlockId,
    /// 煤块。
    pub coal_block: BlockId,
    /// 裂纹遗迹砖。
    pub cracked_brick: BlockId,
    /// 圆石。
    pub cobble: BlockId,
    /// 原木。
    pub log: BlockId,
    /// 垂藤。
    pub vine: BlockId,
    /// 蕨类。
    pub fern: BlockId,
    /// 高草。
    pub tall_grass: BlockId,
    /// 荧光蕨。
    pub glow_fern: BlockId,
    /// 孢球。
    pub spore_bulb: BlockId,
    /// 深渊荧光地衣。
    pub deep_glow_lichen: BlockId,
    /// 沙子。
    pub sand: BlockId,
    /// 红沙。
    pub red_sand: BlockId,
    /// 砂砾。
    pub gravel: BlockId,
    /// 普通岩石。
    pub stone: BlockId,
    /// 水。
    pub water: BlockId,
    /// 熔岩。
    pub lava: BlockId,
    /// 5 类不可破坏契约方块编号集合。
    pub unbreakable: [BlockId; 5],
}

impl WeatherMats {
    /// 从世界生成基础调色板与宿主查表构造 [`WeatherMats`]。
    pub fn from_lookup(base: &Palette, lookup: &impl Fn(&str) -> Option<BlockId>) -> Self {
        let cobble = lookup("base:cobble").unwrap_or(base.stone);
        let coal_block = lookup("base:coal_block").unwrap_or(base.decor.deep_stone);
        let seal = |name: &str| base.outer.block(name).unwrap_or(base.bedrock);
        Self {
            limestone: base.decor.limestone,
            sandstone: base.decor.sandstone,
            deep_stone: base.decor.deep_stone,
            moss_stone: base.decor.moss_stone,
            permafrost: base.decor.permafrost,
            cooled_basalt: base.lava.basalt,
            coal_block,
            cracked_brick: base.outer.block("ruin_brick_cracked").unwrap_or(cobble),
            cobble,
            log: base.log,
            vine: base.decor.flora(Flora::Vine),
            fern: base.decor.flora(Flora::Fern),
            tall_grass: base.decor.flora(Flora::TallGrass),
            glow_fern: base.decor.flora(Flora::GlowFern),
            spore_bulb: base.decor.flora(Flora::SporeBulb),
            deep_glow_lichen: base
                .outer
                .block("specialty_deep_glow_lichen")
                .unwrap_or_else(|| base.decor.flora(Flora::GlowFern)),
            sand: base.sand,
            red_sand: base.red_sand,
            gravel: base.gravel,
            stone: base.stone,
            water: base.water,
            lava: base.lava.source,
            unbreakable: [
                seal("realm_seal_stone"),
                seal("realm_gate_frame"),
                seal("realm_gate_core"),
                seal("ruin_sealed_chest"),
                seal("ruin_sealed_archive"),
            ],
        }
    }

    /// 判断方块是否属于 `UNBREAKABLE` 契约块。
    pub fn is_unbreakable(&self, id: BlockId) -> bool {
        self.unbreakable.contains(&id)
    }

    /// 判断方块是否属于重力下落方块。
    pub fn is_falling(&self, id: BlockId) -> bool {
        id == self.sand || id == self.red_sand || id == self.gravel
    }

    /// 判断方块是否属于流体（水或熔岩）。
    pub fn is_fluid(&self, id: BlockId) -> bool {
        id == self.water || id == self.lava
    }

    /// 按生态与散列值返回本地融合岩层方块。
    pub fn local_rock(&self, biome: Biome, h: u64) -> BlockId {
        match biome {
            Biome::Scrub | Biome::RedSand => {
                if below(h, 4) == 0 {
                    self.deep_stone
                } else {
                    self.sandstone
                }
            }
            Biome::Wetland | Biome::Riverbank | Biome::Rainforest | Biome::SteamForest => {
                if below(h, 3) == 0 {
                    self.limestone
                } else {
                    self.moss_stone
                }
            }
            Biome::Tundra | Biome::SnowRidge | Biome::Taiga => {
                if below(h, 2) == 0 {
                    self.deep_stone
                } else {
                    self.permafrost
                }
            }
            _ => match below(h, 4) {
                0 => self.deep_stone,
                1 => self.moss_stone,
                _ => self.limestone,
            },
        }
    }
}
