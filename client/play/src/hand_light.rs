//! 第一人称的手需要知道的世界情况：手所在处的光、太阳有没有被挡住、手里的方块亮不亮。

use crate::game::VoxelGame;
use glam::{IVec3, Vec3};
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 朝太阳找遮挡走多远、多密。
const REACH: f32 = 48.;
const STEP: f32 = 0.4;

impl VoxelGame {
    /// `eye` 处的天光和方块光，0..1；区块还没照好时当作露天。
    pub fn hand_light_at(&self, eye: Vec3) -> [f32; 2] {
        let on_ring = self.dim.spaces.ring_light(eye).map(|l| [l.sky, l.block]);
        let in_world = || self.light_at(eye.floor().as_ivec3());
        on_ring
            .or_else(|| in_world().map(|l| [l.sky, l.block]))
            .map_or([1., 0.], |l| l.map(|v| f32::from(v) / 15.))
    }

    /// 从 `eye` 朝 `sun` 看过去有没有整格的不透光方块：没有返回 1。
    pub fn sun_reaches(&self, eye: Vec3, sun: Vec3) -> f32 {
        let sun = sun.normalize_or(Vec3::Y);
        let mut last = IVec3::MAX;
        let mut t = STEP;
        while t < REACH {
            let cell = (eye + sun * t).floor().as_ivec3();
            t += STEP;
            if cell == last {
                continue;
            }
            last = cell;
            let block = self.block(BlockPos::new(cell.x, cell.y, cell.z));
            if block.is_some_and(|b| self.registry().is_opaque(b)) {
                return 0.;
            }
        }
        1.
    }

    /// 拿在手里的方块发多亮的光，0..1。
    pub fn held_emission(&self, block: BlockId) -> f32 {
        f32::from(self.registry().emission(block)) / 15.
    }
}
