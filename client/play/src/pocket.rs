//! 试验地块在单机宿主里的接线。维度定义与生成器在 `mw-ruins`。
//!
//! 地块里用的还是真实物料，所以不需要寄存和清除。

use crate::dimension_travel::DimensionRegistry;

pub(crate) use mw_ruins::{plot_dim_world as plot_world, PLOT_PRESET};

/// 把地块维度登记进每一局认得的维度里。
pub(crate) fn register(registry: &mut DimensionRegistry) {
    registry
        .register(mw_ruins::plot_dimension())
        .expect("试验地块只登记一次");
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
