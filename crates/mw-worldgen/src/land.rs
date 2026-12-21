//! 本土地貌带的方块：七种补充地表、沃壤、白桦/松/蒸林的原木和树叶。
//!
//! 名称与材质包里的条目一一对应（`base:biome_surface_*`、`base:log_*`、`base:leaves_*`、
//! `base:topsoil_loam`）。

use crate::palette::{solid, Adder, BlockId, Kind, Shape};
use mw_world::Registry;

/// 补充地貌带的地表，顺序同 [`Surface`]。
pub const SURFACE_NAMES: [&str; 14] = [
    "highland",
    "riverbank",
    "wetland",
    "gravel_flat",
    "snow_ridge",
    "dry_steppe",
    "boreal",
    "lavender",
    "blossom",
    "redwood",
    "rain",
    "grove",
    "birch",
    "golden",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Highland,
    Riverbank,
    Wetland,
    GravelFlat,
    SnowRidge,
    DrySteppe,
    Boreal,
    Lavender,
    Blossom,
    Redwood,
    Rain,
    Grove,
    Birch,
    Golden,
}

/// 树种：决定原木和树叶。橡树沿用最早的 `base:log`、`base:leaves`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Oak,
    Birch,
    Pine,
    Steam,
    /// 赤杉。
    Redwood,
    /// 紫冠树。
    Violet,
    /// 金叶树。
    Golden,
    /// 雨林阔叶树。
    Rain,
}

#[derive(Clone, Debug)]
pub struct Land {
    surfaces: [BlockId; 14],
    /// 沃壤：草原与蒸林带的肥沃填充层。
    pub topsoil_loam: BlockId,
    /// 原木与树叶，下标：白桦、松、蒸林。
    logs: [BlockId; 3],
    leaves: [BlockId; 3],
    /// 赤杉原木。
    log_redwood: BlockId,
    /// 树叶，下标：赤杉、紫冠、金叶、雨林。
    extra_leaves: [BlockId; 4],
}

impl Land {
    pub(crate) fn register(reg: &mut Registry, adder: &mut Adder) -> Result<Land, String> {
        let mut surfaces = [mw_world::AIR; 14];
        for (s, n) in surfaces.iter_mut().zip(SURFACE_NAMES) {
            // 顶、侧、底各占一个贴图槽，否则三面都取到侧面图。
            let kind = Kind {
                top_bottom: true,
                ..solid(600)
            };
            *s = adder.add(reg, &format!("biome_surface_{n}"), kind)?;
        }
        let topsoil_loam = adder.add(reg, "topsoil_loam", solid(500))?;
        let mut logs = [mw_world::AIR; 3];
        let mut leaves = [mw_world::AIR; 3];
        for (i, n) in ["birch", "pine", "steam"].into_iter().enumerate() {
            logs[i] = adder.add(reg, &format!("log_{n}"), solid(1200))?;
            leaves[i] = adder.add(
                reg,
                &format!("leaves_{n}"),
                Kind {
                    shape: Shape::Cutout,
                    break_ms: 200,
                    sway: true,
                    light: None,
                    top_bottom: false,
                },
            )?;
        }
        let log_redwood = adder.add(reg, "log_redwood", solid(1200))?;
        let mut extra_leaves = [mw_world::AIR; 4];
        for (slot, n) in extra_leaves
            .iter_mut()
            .zip(["redwood", "violet", "golden", "rain"])
        {
            *slot = adder.add(
                reg,
                &format!("leaves_{n}"),
                Kind {
                    shape: Shape::Cutout,
                    break_ms: 200,
                    sway: true,
                    light: None,
                    top_bottom: false,
                },
            )?;
        }
        Ok(Land {
            surfaces,
            topsoil_loam,
            logs,
            leaves,
            log_redwood,
            extra_leaves,
        })
    }

    pub fn surface(&self, s: Surface) -> BlockId {
        self.surfaces[s as usize]
    }

    /// 按 [`SURFACE_NAMES`] 的顺序取第 `i` 种地表。
    pub fn surface_at(&self, i: usize) -> BlockId {
        self.surfaces[i]
    }

    /// 是不是这里登记的树干或树叶（不含橡树）。
    pub fn is_tree(&self, id: BlockId) -> bool {
        self.logs.contains(&id)
            || self.leaves.contains(&id)
            || self.extra_leaves.contains(&id)
            || id == self.log_redwood
    }

    /// 该树种的（原木，树叶）。橡树用调色板里最早的两个方块，由调用方给出。
    pub fn wood(&self, species: Species, oak: (BlockId, BlockId)) -> (BlockId, BlockId) {
        match species {
            Species::Oak => oak,
            Species::Birch => (self.logs[0], self.leaves[0]),
            Species::Pine => (self.logs[1], self.leaves[1]),
            Species::Steam => (self.logs[2], self.leaves[2]),
            Species::Redwood => (self.log_redwood, self.extra_leaves[0]),
            Species::Violet => (oak.0, self.extra_leaves[1]),
            Species::Golden => (self.logs[0], self.extra_leaves[2]),
            Species::Rain => (oak.0, self.extra_leaves[3]),
        }
    }
}
