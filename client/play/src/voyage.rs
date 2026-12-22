//! 远行在单机宿主里的接线。规则在 `mw-voyage`。

use crate::dimension_travel::DimensionRegistry;
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 每一局都认得的外域维度。
pub(crate) fn dimensions() -> DimensionRegistry {
    let mut registry = DimensionRegistry::default();
    let id = DimensionId::parse(mw_voyage::FAR_DIMENSION).expect("远外域标识");
    let def = DimensionDef {
        id,
        pin: GeneratorPin {
            preset: mw_voyage::FAR_PRESET.into(),
            ..GeneratorPin::default()
        },
        spawn: None,
    };
    registry.register(def).expect("远外域只登记一次");
    registry
}

#[cfg(test)]
mod tests {
    use crate::game::VoxelGame;
    use mw_stream::StreamConfig;
    use mw_world::BlockRegistry;

    #[test]
    fn a_new_game_knows_the_far_region_and_can_go_there() {
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::new(5, cfg).expect("open");
        assert!(g
            .known_dimensions()
            .iter()
            .any(|d| d.as_str() == mw_voyage::FAR_DIMENSION));
        let arrival = g.dim_command("far").expect("换到远外域");
        assert!(arrival.created);
        assert!(g.registry.lookup("base:ore_tungsten").is_some());
    }
}
