//! 不归区块渲染器管的方块物体：固定结构、移动物体和其他玩家，以及没有区块时的天空。
use crate::geometry::{Batch, Camera};
use crate::pipeline::{PassSet, Passes};
use crate::voxel::VoxelRenderer;
use bytemuck::bytes_of;
use wgpu::*;

/// 区块之前画的部分用到的东西。
pub(super) struct Fixed<'a> {
    pub passes: &'a Passes,
    pub scene: &'a PassSet,
    pub mesh: &'a Buffer,
    pub structures: &'a Batch,
    pub moving: &'a Batch,
}

impl Fixed<'_> {
    /// 没有区块时的天空、固定结构和移动物体。
    pub fn draw(&self, pass: &mut RenderPass<'_>, sky: bool) {
        let (p, passes) = (self.passes, self.scene);
        // 区块渲染器自己在不透明之后画天空。
        if sky {
            pass.set_pipeline(&passes.sky);
            pass.set_bind_group(0, &p.global, &[]);
            pass.draw(0..3, 0..1);
        }
        self.cubes(pass, &passes.terrain, &p.global);
    }

    fn cubes(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline, camera: &BindGroup) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, camera, &[]);
        pass.set_bind_group(1, &self.passes.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(pass);
        self.moving.draw(pass);
    }

    /// 把相机翻到水面底下，给 [`Self::mirrored`] 用。
    pub fn aim(&self, queue: &Queue, voxels: &VoxelRenderer, seconds: f32) {
        let Some(day) = voxels.daylight() else { return };
        for (k, at) in voxels.planar_views() {
            let camera = Camera::reflected(at.view_proj, at.eye, seconds, day, at.cut);
            queue.write_buffer(&self.passes.mirrored[k].0, 0, bytes_of(&camera));
        }
    }

    /// 有没有要补进水中倒影的物体。
    pub fn any(&self) -> bool {
        !self.structures.is_empty() || !self.moving.is_empty()
    }

    /// 往第几张水中倒影上画这些物体。
    pub fn mirrored(&self, pass: &mut RenderPass<'_>, k: usize) {
        self.cubes(pass, &self.scene.above, &self.passes.mirrored[k].1);
    }
}
