//! 试验地块在单机宿主里的接线：登记维度和生成预设。布局与生成阶段在 `mw-ruins`。
//!
//! 单机只有一个玩家，固定用分配序号 0 的那一格。进出暂时用 `/dim pocket` 与 `/dim main`。
//! 地块里用的还是真实物料，所以不需要寄存和清除。

use crate::dimension_travel::DimensionRegistry;
use mw_ruins::{plot_min, plot_worldgen, spiral_cell, PlotBlocks, PlotStage};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;
use mw_worldgen::{Palette, WorldGen};

/// 生成器目录里的预设名。
pub(crate) const PLOT_PRESET: &str = "pocket-plot";
/// 维度标识。
pub(crate) const PLOT_DIMENSION: &str = "base:pocket";

/// 只有地块外壳的生成器。
pub(crate) fn plot_world(seed: i64, palette: Palette) -> Result<WorldGen, String> {
    // 占位用的方块都挖不掉，又自带微光：壳里照不进天光。
    let block = |name| {
        palette
            .outer
            .block(name)
            .ok_or_else(|| format!("方块表里没有 {name}"))
    };
    let blocks = PlotBlocks {
        boundary: block("realm_seal_stone")?,
        void_fill: block("realm_gate_core")?,
    };
    Ok(plot_worldgen(seed, palette, PlotStage { blocks }))
}

/// 把地块维度登记进每一局认得的维度里。落点在本格地板正中。
pub(crate) fn register(registry: &mut DimensionRegistry) {
    let (i, j) = spiral_cell(0).expect("序号 0 在范围内");
    let [x, y, z] = plot_min(i, j).expect("序号 0 在范围内");
    let def = DimensionDef {
        id: DimensionId::parse(PLOT_DIMENSION).expect("地块维度标识"),
        pin: GeneratorPin {
            preset: PLOT_PRESET.into(),
            ..GeneratorPin::default()
        },
        spawn: Some([x + 32, y, z + 32]),
    };
    registry.register(def).expect("试验地块只登记一次");
}

#[cfg(test)]
mod tests {
    use crate::game::VoxelGame;
    use mw_player::FrameInput;
    use mw_stream::StreamConfig;
    use mw_world::{BlockPos, BlockRegistry, AIR};

    #[test]
    fn a_player_lands_inside_the_plot_and_can_come_back() {
        let cfg = StreamConfig {
            radius_h: 3,
            radius_v: 2,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(5, cfg).expect("open");
        assert!(g.dim_command("pocket").expect("进地块").created);
        for _ in 0..400 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // 格 (0,0) 的可用空间从 (32,64,32) 起：最底层是地板，下面是外壳，上面是空的。
        let name = |g: &VoxelGame, y| {
            let id = g.block(BlockPos::new(64, y, 64)).expect("已载入");
            g.registry().def(id).map(|d| d.name.clone()).unwrap()
        };
        assert_eq!(name(&g, 63), "base:realm_seal_stone");
        assert_eq!(name(&g, 64), "base:realm_gate_core");
        assert_eq!(g.block(BlockPos::new(64, 65, 64)), Some(AIR));
        let feet = g.player().body.pos;
        assert!((feet.y - 65.0).abs() < 0.5, "站在地板上：{feet:?}");
        g.dim_command(mw_worldgen::dimension::DimensionId::main().as_str())
            .expect("回主世界");
        assert!(g.active_dimension().is_main());
    }
}
