//! 地表装饰与新增地质方块的登记：植物、仙人掌、黏土、深层岩、冰。

use crate::palette::{solid, Adder, BlockId, Kind, Shape};
use mw_world::Registry;

/// 十字形植物。名称与材质包里的条目一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Flora {
    GrassTuft,
    TallGrass,
    BloomGold,
    BloomBlue,
    BloomWhite,
    BloomViolet,
    Fern,
    ShroomBrown,
    ShroomRed,
    ShroomPale,
    NeedleShrub,
    PineSprout,
    SnowTuft,
    IceBloom,
    Reed,
    Cattail,
    BogFlower,
    GlowFern,
    SporeBulb,
    DryBush,
    ThornShrub,
    DryTuft,
    CactusFlower,
    Shrub,
    Lavender,
    BloomRed,
    BloomPink,
    /// 树冠下垂着的藤。
    Vine,
    /// 浅水底的海草。
    Seagrass,
    /// 结着果的野浆果丛。
    BerryBush,
}

impl Flora {
    pub const ALL: [Flora; 30] = {
        use Flora::*;
        [
            GrassTuft,
            TallGrass,
            BloomGold,
            BloomBlue,
            BloomWhite,
            BloomViolet,
            Fern,
            ShroomBrown,
            ShroomRed,
            ShroomPale,
            NeedleShrub,
            PineSprout,
            SnowTuft,
            IceBloom,
            Reed,
            Cattail,
            BogFlower,
            GlowFern,
            SporeBulb,
            DryBush,
            ThornShrub,
            DryTuft,
            CactusFlower,
            Shrub,
            Lavender,
            BloomRed,
            BloomPink,
            Vine,
            Seagrass,
            BerryBush,
        ]
    };

    pub fn name(self) -> &'static str {
        use Flora::*;
        match self {
            GrassTuft => "grass_tuft",
            TallGrass => "tall_grass",
            BloomGold => "bloom_gold",
            BloomBlue => "flower_blue",
            BloomWhite => "bloom_white",
            BloomViolet => "flower_violet",
            Fern => "fern",
            ShroomBrown => "shroom_brown",
            ShroomRed => "shroom_red",
            ShroomPale => "shroom_pale",
            NeedleShrub => "needle_shrub",
            PineSprout => "pine_sprout",
            SnowTuft => "snow_tuft",
            IceBloom => "ice_bloom",
            Reed => "reed",
            Cattail => "cattail",
            BogFlower => "bog_flower",
            GlowFern => "glow_fern",
            SporeBulb => "spore_bulb",
            DryBush => "dry_bush",
            ThornShrub => "thorn_shrub",
            DryTuft => "dry_tuft",
            CactusFlower => "cactus_flower",
            Shrub => "shrub",
            Lavender => "lavender",
            BloomRed => "flower_red",
            BloomPink => "bloom_pink",
            Vine => "leaf_vine",
            Seagrass => "sea_grass",
            BerryBush => "wild_berry_bush",
        }
    }

    /// 随风摆动。
    fn sways(self) -> bool {
        use Flora::*;
        matches!(
            self,
            TallGrass
                | GrassTuft
                | Fern
                | SnowTuft
                | Reed
                | Cattail
                | DryTuft
                | Shrub
                | Lavender
                | BloomPink
                | Vine
                | Seagrass
        )
    }

    /// 自发光：亮度与颜色。
    fn light(self) -> Option<(u8, [u8; 3])> {
        match self {
            Flora::GlowFern => Some((5, [0x66, 0xff, 0xcc])),
            Flora::SporeBulb => Some((3, [0xa6, 0xff, 0x6a])),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Decor {
    flora: Vec<BlockId>,
    /// 仙人掌：顶面与侧面不同的实心方块。
    pub cactus: BlockId,
    pub clay: BlockId,
    /// 深层岩：低处替换普通岩石。
    pub deep_stone: BlockId,
    /// 冷水面的冰，半透明实心。
    pub ice: BlockId,
    /// 沉积岩盖层：温润地貌的石灰岩、干燥地貌的砂岩。
    pub limestone: BlockId,
    pub sandstone: BlockId,
    /// 冻原的填充层。
    pub permafrost: BlockId,
    /// 湿地岸边与浅水底的沉积。
    pub silt: BlockId,
    /// 湿润地貌浅层岩面的苔石。
    pub moss_stone: BlockId,
}

impl Decor {
    pub fn flora(&self, f: Flora) -> BlockId {
        self.flora[f as usize]
    }

    /// 植物（穿得过去、不挡视线的装饰）。
    pub fn is_flora(&self, id: BlockId) -> bool {
        self.flora.contains(&id)
    }

    pub(crate) fn register(reg: &mut Registry, adder: &mut Adder) -> Result<Decor, String> {
        let mut flora = Vec::with_capacity(Flora::ALL.len());
        for f in Flora::ALL {
            flora.push(adder.add(
                reg,
                f.name(),
                Kind {
                    shape: match f {
                        Flora::Vine => Shape::Drape,
                        Flora::Seagrass => Shape::Sea,
                        _ => Shape::Plant,
                    },
                    break_ms: 0,
                    sway: f.sways(),
                    light: f.light(),
                    top_bottom: false,
                },
            )?);
        }
        Ok(Decor {
            flora,
            cactus: adder.add(
                reg,
                "cactus",
                Kind {
                    top_bottom: true,
                    ..solid(400)
                },
            )?,
            clay: adder.add(reg, "clay", solid(600))?,
            deep_stone: adder.add(reg, "deep_stone", solid(2200))?,
            ice: adder.add(
                reg,
                "ice",
                Kind {
                    shape: Shape::Glass,
                    ..solid(300)
                },
            )?,
            limestone: adder.add(reg, "limestone", solid(1400))?,
            sandstone: adder.add(reg, "sandstone", solid(1200))?,
            permafrost: adder.add(reg, "permafrost", solid(900))?,
            silt: adder.add(reg, "silt", solid(400))?,
            moss_stone: adder.add(reg, "moss_stone", solid(1500))?,
        })
    }
}
