//! 试验地块作为一个维度：标识、生成器预设、落脚处。单机与服务端共用。
//!
//! 目前所有人用同一格（分配序号 0）。进出用 `/dim pocket` 与 `/dim main`。

use crate::{plot_min, plot_worldgen, spiral_cell, PlotBlocks, PlotStage};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;
use mw_worldgen::{Palette, WorldGen};

/// 生成器目录里的预设名。
pub const PLOT_PRESET: &str = "pocket-plot";
/// 维度标识。
pub const PLOT_DIMENSION: &str = "base:pocket";
/// 外壳用的两种方块：挖不掉，自带微光，壳里照不进天光。
pub const PLOT_SHELL: [&str; 2] = ["realm_seal_stone", "realm_gate_core"];

/// 只有地块外壳的生成器。
pub fn plot_dim_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    let block = |name| {
        palette
            .outer
            .block(name)
            .ok_or_else(|| format!("方块表里没有 {name}"))
    };
    let blocks = PlotBlocks {
        boundary: block(PLOT_SHELL[0])?,
        void_fill: block(PLOT_SHELL[1])?,
    };
    Ok(plot_worldgen(seed, palette, PlotStage { blocks }))
}

/// 维度定义。落点在本格地板正中。
pub fn plot_dimension() -> DimensionDef {
    let (i, j) = spiral_cell(0).expect("序号 0 在范围内");
    let [x, y, z] = plot_min(i, j).expect("序号 0 在范围内");
    DimensionDef {
        id: DimensionId::parse(PLOT_DIMENSION).expect("地块维度标识"),
        pin: GeneratorPin {
            preset: PLOT_PRESET.into(),
            ..GeneratorPin::default()
        },
        spawn: Some([x + 32, y, z + 32]),
    }
}
