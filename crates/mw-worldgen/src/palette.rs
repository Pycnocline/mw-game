//! 生成器用到的方块表。向注册表登记名称，得到编号。

pub use mw_world::BlockId;
use mw_world::{BlockDef, Registry, UNBREAKABLE};

#[derive(Clone, Copy)]
enum Shape {
    Full,
    Cutout,
    Water,
    Plant,
}

#[derive(Clone, Copy)]
struct Kind {
    shape: Shape,
    break_ms: u32,
    sway: bool,
}

const fn solid(break_ms: u32) -> Kind {
    Kind {
        shape: Shape::Full,
        break_ms,
        sway: false,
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
    pub snow: BlockId,
    pub log: BlockId,
    pub leaves: BlockId,
    pub bedrock: BlockId,
    pub ore: [BlockId; 8],
    pub root: [BlockId; ROOT_COUNT],
    /// 地貌带特产：赤晶簇、胶汁藤、霜苔，顺序同 `specialty::SPECIALTIES`。
    pub specialty: [BlockId; 3],
}

impl Palette {
    /// 向注册表登记生成器需要的全部方块。已登记同名方块时报错。
    pub fn register(reg: &mut Registry) -> Result<Palette, String> {
        let mut tex = 0u32;
        let mut add = |reg: &mut Registry, name: &str, kind: Kind| {
            tex += 1;
            let mut d = BlockDef::solid(&format!("base:{name}"), tex);
            d.break_ms = kind.break_ms;
            if name == "grass" {
                // 草方块顶、侧、底各用一个纹理编号，面顺序同 `Face::ALL`（±X、±Y、±Z）。
                let (top, bottom) = (tex + 1, tex + 2);
                tex += 2;
                d.textures = [
                    d.textures[0],
                    d.textures[0],
                    top,
                    bottom,
                    d.textures[0],
                    d.textures[0],
                ];
            }
            match kind.shape {
                Shape::Full => {}
                Shape::Cutout => d.opaque = false,
                Shape::Water => {
                    (d.solid, d.opaque, d.liquid, d.translucent) = (false, false, true, true);
                }
                Shape::Plant => {
                    (d.solid, d.opaque, d.waving) = (false, false, kind.sway);
                }
            }
            reg.register(d)
        };
        let mut ore = [mw_world::AIR; 8];
        let mut root = [mw_world::AIR; ROOT_COUNT];
        let mut specialty = [mw_world::AIR; 3];
        let p = Palette {
            air: mw_world::AIR,
            stone: add(reg, "stone", solid(1500))?,
            dirt: add(reg, "dirt", solid(500))?,
            grass: add(reg, "grass", solid(600))?,
            sand: add(reg, "sand", solid(500))?,
            red_sand: add(reg, "red_sand", solid(500))?,
            gravel: add(reg, "gravel", solid(600))?,
            water: add(
                reg,
                "water",
                Kind {
                    shape: Shape::Water,
                    break_ms: UNBREAKABLE,
                    sway: false,
                },
            )?,
            snow: add(reg, "snow", solid(200))?,
            log: add(reg, "log", solid(1200))?,
            leaves: add(
                reg,
                "leaves",
                Kind {
                    shape: Shape::Cutout,
                    break_ms: 200,
                    sway: true,
                },
            )?,
            bedrock: add(reg, "bedrock", solid(UNBREAKABLE))?,
            ore: {
                for (i, n) in ORE_NAMES.iter().enumerate() {
                    ore[i] = add(reg, &format!("ore_{n}"), solid(3000))?;
                }
                ore
            },
            root: {
                for (i, r) in root.iter_mut().enumerate() {
                    *r = add(reg, &format!("ore_root_{i}"), solid(UNBREAKABLE))?;
                }
                root
            },
            specialty: {
                for (r, n) in specialty
                    .iter_mut()
                    .zip(["red_crystal", "resin_vine", "frost_moss"])
                {
                    *r = add(
                        reg,
                        &format!("specialty_{n}"),
                        Kind {
                            shape: Shape::Plant,
                            break_ms: 100,
                            sway: n != "red_crystal",
                        },
                    )?;
                }
                specialty
            },
        };
        Ok(p)
    }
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
