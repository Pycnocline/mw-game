//! 找出身边正在鸣响（发光外观）的报警蜂鸣器。单机与联机都只看已加载的方块。

use crate::game::VoxelGame;
use mw_world::{ChunkPos, World};

/// 鸣响中蜂鸣器的方块名。
const LIT: &str = "base:alarm_horn_lit";

/// `radius` 格内离 `at` 最近的 `lit` 方块中心。
fn nearest(world: &World, lit: mw_world::BlockId, at: [f32; 3], radius: f32) -> Option<[f32; 3]> {
    let corner = |sign: f32| {
        let [x, y, z] = at.map(|v| (v + sign * radius).floor() as i32);
        mw_world::BlockPos::new(x, y, z).chunk()
    };
    let (lo, hi) = (corner(-1.0), corner(1.0));
    let mut best: Option<(f32, [f32; 3])> = None;
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let pos = ChunkPos::new(x, y, z);
                let Some(chunk) = world.chunk(pos) else {
                    continue;
                };
                // 调色板里没有就不用逐格看。
                if !chunk.palette().contains(&lit) {
                    continue;
                }
                let origin = pos.origin();
                for (l, _) in chunk.iter().filter(|(_, b)| *b == lit) {
                    let p = origin.offset([l.x.into(), l.y.into(), l.z.into()]);
                    let centre = [p.x, p.y, p.z].map(|v| v as f32 + 0.5);
                    let d: f32 = (0..3).map(|i| (centre[i] - at[i]).powi(2)).sum();
                    if d < radius * radius && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, centre));
                    }
                }
            }
        }
    }
    best.map(|(_, centre)| centre)
}

impl VoxelGame {
    /// `radius` 格内最近的鸣响中蜂鸣器的方块中心；没有为 `None`。
    pub fn sounding_horn_near(&self, at: [f32; 3], radius: f32) -> Option<[f32; 3]> {
        let lit = mw_world::BlockRegistry::lookup(self.registry(), LIT)?;
        nearest(self.dim.streamer.world(), lit, at, radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockId, BlockPos, Chunk, AIR};

    #[test]
    fn finds_the_closest_lit_block_within_the_radius() {
        let lit = BlockId(7);
        let mut world = World::new();
        for x in -1..2 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        }
        let ear = [1.5, 1.5, 1.5];
        assert_eq!(nearest(&world, lit, ear, 24.0), None);
        world.set_block(BlockPos::new(20, 1, 1), lit);
        world.set_block(BlockPos::new(-5, 1, 1), lit);
        assert_eq!(nearest(&world, lit, ear, 24.0), Some([-4.5, 1.5, 1.5]));
        assert_eq!(nearest(&world, lit, ear, 5.0), None);
        world.set_block(BlockPos::new(-5, 1, 1), AIR);
        assert_eq!(nearest(&world, lit, ear, 24.0), Some([20.5, 1.5, 1.5]));
    }
}
