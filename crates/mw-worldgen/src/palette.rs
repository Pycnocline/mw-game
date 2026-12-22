//! 生成器用到的方块表。向注册表登记名称，得到编号。

use crate::decor::Decor;
use crate::rare_ore::RareOre;
pub use mw_world::BlockId;
use mw_world::{BlockDef, BlockRegistry, Registry, UNBREAKABLE};

#[derive(Clone, Copy)]
pub(crate) enum Shape {
    Full,
    Cutout,
    Plant,
    /// 垂挂物：同植物，但不靠下方支撑。
    Drape,
    /// 水里的植物：整格同时是水源，须在水登记之后。
    Sea,
    /// 半透明实心（冰）。
    Glass,
}
pub(crate) use crate::palette_fluid::{FluidParams, WATER};

#[derive(Clone, Copy)]
pub(crate) struct Kind {
    pub shape: Shape,
    pub break_ms: u32,
    pub sway: bool,
    /// 自发光：亮度与颜色。
    pub light: Option<(u8, [u8; 3])>,
    /// 顶面与底面各用独立纹理编号（草、仙人掌）。
    pub top_bottom: bool,
}

pub(crate) const fn solid(break_ms: u32) -> Kind {
    Kind {
        shape: Shape::Full,
        break_ms,
        sway: false,
        light: None,
        top_bottom: false,
    }
}

/// 重力方块：下方没有支撑就会下落（见 `mw_world::gravity`）。
pub const FALLING: [&str; 3] = ["sand", "red_sand", "gravel"];

/// 逐个登记方块并分配互不重复的纹理编号。
pub(crate) struct Adder {
    pub(crate) tex: u32,
}

impl Adder {
    pub(crate) fn add(
        &mut self,
        reg: &mut Registry,
        name: &str,
        kind: Kind,
    ) -> Result<BlockId, String> {
        self.tex += 1;
        let mut d = BlockDef::solid(&format!("base:{name}"), self.tex);
        d.break_ms = kind.break_ms;
        d.falling = FALLING.contains(&name);
        d.harvest = crate::harvest::harvest_req(name);
        if kind.top_bottom {
            // 顶、侧、底各用一个纹理编号，面顺序同 `Face::ALL`（±X、±Y、±Z）。
            let (side, top, bottom) = (self.tex, self.tex + 1, self.tex + 2);
            self.tex += 2;
            d.textures = [side, side, top, bottom, side, side];
        }
        if let Some((level, color)) = kind.light {
            (d.emission, d.emission_color) = (level, color);
        }
        match kind.shape {
            Shape::Full => {}
            Shape::Cutout => d.opaque = false,
            Shape::Plant => {
                (d.solid, d.opaque, d.waving) = (false, false, kind.sway);
                d.needs_support = true;
            }
            Shape::Sea => {
                let water = reg.lookup(WATER.name).and_then(|id| reg.fluid(id));
                d.fluid = Some(water.ok_or("水还没有登记")?);
                (d.solid, d.opaque, d.waving) = (false, false, kind.sway);
                (d.liquid, d.needs_support) = (true, true);
            }
            Shape::Drape => (d.solid, d.opaque, d.waving) = (false, false, kind.sway),
            Shape::Glass => {
                (d.opaque, d.translucent) = (false, true);
            }
        }
        reg.register(d)
    }
}

/// 矿石名称：前 4 项为主矿与伴生矿，后 4 项为痕量矿。
pub const ORE_NAMES: [&str; 8] = [
    "iron", "copper", "coal", "tin", "zinc", "nickel", "sulfur", "quartz",
];
/// 带矿根的矿床数量，与默认矿床表对应。
pub const ROOT_COUNT: usize = 5;

#[derive(Clone, Debug)]
pub struct Palette {
    pub air: BlockId,
    pub stone: BlockId,
    pub dirt: BlockId,
    pub grass: BlockId,
    pub sand: BlockId,
    pub red_sand: BlockId,
    pub gravel: BlockId,
    pub water: BlockId,
    /// 熔岩与它生成的岩石。
    pub lava: crate::lava::Lava,
    pub snow: BlockId,
    pub log: BlockId,
    pub leaves: BlockId,
    pub bedrock: BlockId,
    pub ore: [BlockId; 8],
    pub root: [BlockId; ROOT_COUNT],
    /// 地貌带特产：赤晶簇、胶汁藤、霜苔，顺序同 `specialty::SPECIALTIES`。
    pub specialty: [BlockId; 3],
    pub decor: Decor,
    /// 本土地貌带的地表、沃壤和各树种的木材。
    pub land: crate::land::Land,
    /// 外域、遗迹、浮礁与封印区的方块。
    pub outer: crate::outer::Outer,
    /// 流体田的地表标记。
    pub markers: crate::fluid_markers::Markers,
    /// 别的包登记的稀有矿，见 [`crate::rare_ore`]。默认没有。
    pub rare: Vec<RareOre>,
}

impl Palette {
    /// 按方块名（如 `base:ore_tin`）查普通矿石；不是这几种矿返回 `None`。
    pub fn ore_named(&self, block: &str) -> Option<BlockId> {
        let name = block.strip_prefix("base:ore_")?;
        let i = ORE_NAMES.iter().position(|n| *n == name)?;
        Some(self.ore[i])
    }

    /// 换上稀有矿规格（方块由调用方登记，编号自己查）。
    pub fn with_rare_ores(mut self, rare: Vec<RareOre>) -> Self {
        self.rare = rare;
        self
    }

    /// 是不是树干或树叶。
    pub fn is_tree(&self, id: BlockId) -> bool {
        id == self.log || id == self.leaves || self.land.is_tree(id)
    }

    /// 岩石：普通岩石与深层岩，矿体、洞穴、矿点都只在岩石里生成。
    pub fn is_rock(&self, id: BlockId) -> bool {
        [
            self.stone,
            self.decor.deep_stone,
            self.decor.limestone,
            self.decor.sandstone,
            self.decor.moss_stone,
        ]
        .contains(&id)
    }

    /// 向注册表登记生成器需要的全部方块。已登记同名方块时报错。
    pub fn register(reg: &mut Registry) -> Result<Palette, String> {
        let mut adder = Adder { tex: 0 };
        let mut ore = [mw_world::AIR; 8];
        let mut root = [mw_world::AIR; ROOT_COUNT];
        let mut specialty = [mw_world::AIR; 3];
        let mut p = Palette {
            air: mw_world::AIR,
            stone: adder.add(reg, "stone", solid(1500))?,
            dirt: adder.add(reg, "dirt", solid(500))?,
            grass: adder.add(
                reg,
                "grass",
                Kind {
                    top_bottom: true,
                    ..solid(600)
                },
            )?,
            sand: adder.add(reg, "sand", solid(500))?,
            red_sand: adder.add(reg, "red_sand", solid(500))?,
            gravel: adder.add(reg, "gravel", solid(600))?,
            water: adder.fluid(reg, WATER)?.1,
            lava: Default::default(),
            snow: adder.add(reg, "snow", solid(200))?,
            log: adder.add(reg, "log", solid(1200))?,
            leaves: adder.add(
                reg,
                "leaves",
                Kind {
                    shape: Shape::Cutout,
                    break_ms: 200,
                    sway: true,
                    light: None,
                    top_bottom: false,
                },
            )?,
            bedrock: adder.add(reg, "bedrock", solid(UNBREAKABLE))?,
            ore: {
                for (i, n) in ORE_NAMES.iter().enumerate() {
                    ore[i] = adder.add(reg, &format!("ore_{n}"), solid(3000))?;
                }
                ore
            },
            root: {
                for (i, r) in root.iter_mut().enumerate() {
                    *r = adder.add(reg, &format!("ore_root_{i}"), solid(UNBREAKABLE))?;
                }
                root
            },
            specialty: {
                for (r, n) in specialty
                    .iter_mut()
                    .zip(["red_crystal", "resin_vine", "frost_moss"])
                {
                    *r = adder.add(
                        reg,
                        &format!("specialty_{n}"),
                        Kind {
                            shape: Shape::Plant,
                            break_ms: 100,
                            sway: n != "red_crystal",
                            light: None,
                            top_bottom: false,
                        },
                    )?;
                }
                specialty
            },
            decor: Decor::register(reg, &mut adder)?,
            land: crate::land::Land::register(reg, &mut adder)?,
            markers: crate::fluid_markers::Markers::register(reg, &mut adder)?,
            outer: crate::outer::Outer::register(reg, &mut adder)?,
            rare: Vec::new(),
        };
        // 熔岩要引用水的流体类别，所以排在最后登记，已有方块的编号不变。
        p.lava = crate::lava::Lava::register(reg, &mut adder, p.water)?;
        p.outer.register_far(reg, &mut adder)?;
        register_snow_layer(reg, &mut adder)?;
        Ok(p)
    }
}

/// 积雪的薄层：不挡路、一碰就碎、能被别的方块顶掉，脚下没有支撑时消失。
fn register_snow_layer(reg: &mut Registry, adder: &mut Adder) -> Result<(), String> {
    adder.tex += 1;
    let mut d = BlockDef::solid(mw_world::SNOW_LAYER, adder.tex);
    (d.solid, d.opaque, d.needs_support, d.break_ms) = (false, false, true, 0);
    let slab = mw_world::Aabb::new([0, 0, 0], [32, 4, 32]);
    d.shape = mw_world::Shape::Boxes([slab].into());
    reg.register(d).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockRegistry;

    #[test]
    fn registers_unique_names() {
        let mut r = Registry::new();
        let p = Palette::register(&mut r).unwrap();
        assert_eq!(r.lookup("base:stone"), Some(p.stone));
        assert!(Palette::register(&mut r).is_err());
        assert!(!r.is_solid(p.water));
    }

    #[test]
    fn grass_has_distinct_top_side_and_bottom_textures() {
        let mut r = Registry::new();
        let p = Palette::register(&mut r).unwrap();
        let t = r.def(p.grass).unwrap().textures;
        assert_ne!(t[2], t[0], "顶与侧不同");
        assert_ne!(t[3], t[0], "底与侧不同");
        assert_ne!(t[2], t[3], "顶与底不同");
        assert!([0, 1, 4, 5].iter().all(|&i| t[i] == t[0]));
        assert_eq!(
            r.def(p.dirt).unwrap().textures,
            [r.def(p.dirt).unwrap().textures[0]; 6]
        );
    }
}
