//! 本土地貌带的方块：七种补充地表、沃壤、白桦/松/蒸林的原木和树叶。
//!
//! 名称与材质包里的条目一一对应（`base:biome_surface_*`、`base:log_*`、`base:leaves_*`、
//! `base:topsoil_loam`）。

use crate::palette::{solid, Adder, BlockId, Kind, Shape};
use mw_world::Registry;

/// 补充地貌带的地表，顺序同 [`Surface`]。
pub const SURFACE_NAMES: [&str; 7] = [
    "highland",
    "riverbank",
    "wetland",
    "gravel_flat",
    "snow_ridge",
    "dry_steppe",
    "boreal",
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
}

/// 树种：决定原木和树叶。橡树沿用最早的 `base:log`、`base:leaves`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Oak,
    Birch,
    Pine,
    Steam,
}

#[derive(Clone, Debug)]
pub struct Land {
    surfaces: [BlockId; 7],
    /// 沃壤：草原与蒸林带的肥沃填充层。
    pub topsoil_loam: BlockId,
    /// 原木与树叶，下标：白桦、松、蒸林。
    logs: [BlockId; 3],
    leaves: [BlockId; 3],
}

impl Land {
    pub(crate) fn register(reg: &mut Registry, adder: &mut Adder) -> Result<Land, String> {
        let mut surfaces = [mw_world::AIR; 7];
        for (s, n) in surfaces.iter_mut().zip(SURFACE_NAMES) {
            *s = adder.add(reg, &format!("biome_surface_{n}"), solid(600))?;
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
        Ok(Land {
            surfaces,
            topsoil_loam,
            logs,
            leaves,
        })
    }

    pub fn surface(&self, s: Surface) -> BlockId {
        self.surfaces[s as usize]
    }

    /// 按 [`SURFACE_NAMES`] 的顺序取第 `i` 种地表。
    pub fn surface_at(&self, i: usize) -> BlockId {
        self.surfaces[i]
    }

    /// 该树种的（原木，树叶）。橡树用调色板里最早的两个方块，由调用方给出。
    pub fn wood(&self, species: Species, oak: (BlockId, BlockId)) -> (BlockId, BlockId) {
        match species {
            Species::Oak => oak,
            Species::Birch => (self.logs[0], self.leaves[0]),
            Species::Pine => (self.logs[1], self.leaves[1]),
            Species::Steam => (self.logs[2], self.leaves[2]),
        }
    }
}
