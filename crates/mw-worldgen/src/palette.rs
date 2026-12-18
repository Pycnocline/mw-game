//! 生成器用到的方块表。向注册表登记名称，得到编号。

pub use mw_world::BlockId;
use mw_world::{BlockDef, Registry};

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
        let mut tex = 0u16;
        let mut add = |reg: &mut Registry, name: &str, solid: bool, opaque: bool| {
            tex += 1;
            let mut d = BlockDef::solid(&format!("base:{name}"), tex);
            (d.solid, d.opaque) = (solid, opaque);
            reg.register(d)
        };
        let mut ore = [mw_world::AIR; 8];
        let mut root = [mw_world::AIR; ROOT_COUNT];
        let mut specialty = [mw_world::AIR; 3];
        let p = Palette {
            air: mw_world::AIR,
            stone: add(reg, "stone", true, true)?,
            dirt: add(reg, "dirt", true, true)?,
            grass: add(reg, "grass", true, true)?,
            sand: add(reg, "sand", true, true)?,
            red_sand: add(reg, "red_sand", true, true)?,
            gravel: add(reg, "gravel", true, true)?,
            water: add(reg, "water", false, false)?,
            snow: add(reg, "snow", true, true)?,
            log: add(reg, "log", true, true)?,
            leaves: add(reg, "leaves", true, false)?,
            bedrock: add(reg, "bedrock", true, true)?,
            ore: {
                for (i, n) in ORE_NAMES.iter().enumerate() {
                    ore[i] = add(reg, &format!("ore_{n}"), true, true)?;
                }
                ore
            },
            root: {
                for (i, r) in root.iter_mut().enumerate() {
                    *r = add(reg, &format!("ore_root_{i}"), true, true)?;
                }
                root
            },
            specialty: {
                for (r, n) in specialty
                    .iter_mut()
                    .zip(["red_crystal", "resin_vine", "frost_moss"])
                {
                    *r = add(reg, &format!("specialty_{n}"), false, false)?;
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
}
