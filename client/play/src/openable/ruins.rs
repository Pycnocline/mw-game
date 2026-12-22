//! 地下遗迹在单机宿主里的接线：普通世界加生成阶段，开宝箱时装入内容并换成普通箱子。

use crate::game::VoxelGame;
use mw_ruins::{home_chest_loot, HomeRuinStage, CHEST_BLOCK};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use mw_worldgen::terrain::LayeredTerrain;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::WorldGen;

/// 给默认预设的生成器接上遗迹；其他预设原样返回。
pub(crate) fn dress(mut gen: WorldGen, preset: &str) -> WorldGen {
    if preset == DEFAULT_PRESET {
        if let Some(stage) = HomeRuinStage::from_palette(&gen.palette) {
            gen.insert_after("trees", Box::new(stage));
        }
    }
    gen
}

impl VoxelGame {
    /// 右键点的是遗迹宝箱时，原地换成装好东西的普通箱子。返回是否换了；之后照常开箱子窗口。
    pub(crate) fn unseal_ruin_chest(&mut self, pos: BlockPos) -> bool {
        let sealed = self.registry.lookup(CHEST_BLOCK);
        if sealed.is_none() || self.dim.streamer.world().block(pos) != sealed {
            return false;
        }
        let Some(chest) = self.registry.lookup("base:chest") else {
            return false;
        };
        let at = [pos.x, pos.y, pos.z].map(i64::from);
        let loot = home_chest_loot(self.seed(), &LayeredTerrain::default(), at);
        if self.set_block(pos, chest).is_none() {
            return false;
        }
        let Some(shared) = self.chest_at(pos) else {
            return true;
        };
        let mut slots = shared.write().unwrap_or_else(|e| e.into_inner());
        let items = self.chests().items().clone();
        for (slot, stack) in loot.iter().enumerate() {
            if let Some(item) = items.id(stack.item) {
                // 隔一格放一样，打开时看得清。
                slots.set_slot(slot * 2, Some(mw_items::ItemStack::new(item, stack.count)));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use mw_player::FrameInput;
    use mw_ruins::{ruin_anchors_in, RuinConfig};
    use mw_stream::StreamConfig;

    #[test]
    fn a_new_world_generates_ruins_and_their_chests_open_with_loot_once() {
        let cfg = StreamConfig {
            radius_h: 2,
            radius_v: 4,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
        let height = LayeredTerrain::default();
        let a = ruin_anchors_in(&RuinConfig::default(), 2026, &height, [-700; 2], [700; 2])[0];
        g.teleport(Vec3::new(
            a.x as f32 + 0.5,
            a.surface as f32 + 2.0,
            a.z as f32 + 0.5,
        ));
        let sealed = g.registry.lookup(CHEST_BLOCK).unwrap();
        let cell = |x: i64, y: i64, z: i64| BlockPos::new(x as i32, y as i32, z as i32);
        for _ in 0..600 {
            g.frame(&FrameInput::default(), 0.016);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let mut found = None;
        for y in a.surface - 24..a.surface {
            for x in a.x - 9..=a.x + 9 {
                for z in a.z - 9..=a.z + 9 {
                    if g.block(cell(x, y, z)) == Some(sealed) {
                        found = Some(cell(x, y, z));
                    }
                }
            }
        }
        let at = found.expect("遗迹里有宝箱");
        assert!(g.unseal_ruin_chest(at));
        let total = |g: &mut VoxelGame| g.chest_at(at).unwrap().read().unwrap().total();
        let first = total(&mut g);
        assert!(first > 0);
        assert!(!g.unseal_ruin_chest(at), "只开一次");
        assert_eq!(total(&mut g), first);
    }
}
