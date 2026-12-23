//! 水面在哪：镜头是不是泡在水里、头顶的水面有多高，画面据此换成水下的颜色；雨落到多高。
use crate::VoxelGame;
use mw_scene::voxel::submerged::Submerged;
use mw_world::{fluid, BlockAccess, BlockPos, BlockRegistry, FluidInfo};

/// 最多往上找这么多格水面，再深就按这么深算。
const REACH: i32 = 96;

impl VoxelGame {
    /// 这一格里的液体表面有多高；不是液体或没加载时为 `None`。
    pub fn liquid_top(&self, [x, y, z]: [i32; 3]) -> Option<f32> {
        let cell = BlockPos::new(x, y, z);
        fluid::surface_y(self.dim.streamer.world(), self.registry(), cell)
    }

    /// `eye` 在水里时给出头顶的水；在空气里或岩浆这类不透光的液体里为 `None`。
    pub fn submerged_at(&self, eye: glam::Vec3) -> Option<Submerged> {
        let world = self.dim.streamer.world();
        let info = clear_liquid(world, self.registry(), eye.to_array())?;
        let cell = eye.floor().as_ivec3();
        let mut top = BlockPos::new(cell.x, cell.y, cell.z);
        for _ in 0..REACH {
            if !fluid::is_full(world, self.registry(), top, info) {
                break;
            }
            top = top.offset([0, 1, 0]);
        }
        let above = world.block(top.offset([0, 1, 0]));
        let surface = match above {
            Some(id) if fluid::lifts_surface(self.registry(), id) => (top.y + 1) as f32,
            _ => fluid::surface_y(world, self.registry(), top)?,
        };
        let light = self.light_at(cell)?;
        Some(Submerged {
            surface,
            sky: f32::from(light.sky) / 15.,
            lamp: f32::from(light.block) / 15.,
        })
    }
    /// 镜头 `eye` 是否浸在熔岩里（用于橙红色遮罩与极短可视距离）。
    pub fn head_in_lava(&self, eye: glam::Vec3) -> bool {
        let world = self.dim.streamer.world();
        let Some(info) = fluid::submerged_in(world, self.registry(), eye.to_array()) else {
            return false;
        };
        self.registry()
            .fluid_kind(info.kind)
            .is_some_and(|k| k.class == mw_world::FluidClass::Lava)
    }
}

fn clear_liquid(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    eye: [f32; 3],
) -> Option<FluidInfo> {
    let info = fluid::submerged_in(world, registry, eye)?;
    let kind = registry.fluid_kind(info.kind)?;
    (kind.translucent && kind.emission == 0).then_some(info)
}
