//! 实验：显卡两遍遮挡剔除。
//!
//! 第一遍画上一帧看得见的区块；用这时的深度做一个逐级取最远值的金字塔，再测全部区块，
//! 补画新露出来的。判断全在显卡上做，结果直接写进间接绘制参数。只依赖渲染器公开的
//! [`mw_graphics::voxel::cull`] 接口。
#![warn(missing_docs)]

mod buffers;
mod pipelines;

use buffers::Buffers;
use mw_graphics::voxel::cull::{ChunkCuller, CullDepth, CullFrame, OVERHANG};
use pipelines::Pipelines;
use wgpu::{Buffer, CommandEncoder, ComputePassDescriptor, Device, Queue};

/// 实验编号，和清单里的一致。
pub const ID: &str = "occlusion-culling";

/// 每个工作组处理的条数，与着色器一致。
const GROUP: u32 = 64;

/// 两遍层级深度剔除器。
pub struct Occlusion {
    pipelines: Pipelines,
    buffers: Buffers,
}

impl Occlusion {
    /// 编译管线。显卡不接受时由渲染器的错误作用域报出。
    pub fn new(device: &Device) -> Self {
        Self {
            pipelines: Pipelines::new(device),
            buffers: Buffers::new(device),
        }
    }
}

impl ChunkCuller for Occlusion {
    fn first(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &CullFrame<'_>,
    ) -> Buffer {
        self.buffers.upload(device, queue, frame);
        let b = &self.buffers;
        let group = self.pipelines.first_group(device, b);
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("occlusion first"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipelines.first);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(b.count().div_ceil(GROUP), 1, 1);
        drop(pass);
        b.first.clone()
    }

    fn second(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &CullFrame<'_>,
        depth: &CullDepth<'_>,
    ) -> Buffer {
        self.buffers.fit_pyramid(device, queue, depth.size);
        let b = &self.buffers;
        let p = &self.pipelines;
        let params = buffers::Params::new(frame, depth.size, b.levels().len() as u32, OVERHANG);
        queue.write_buffer(&b.params, 0, bytemuck::bytes_of(&params));
        let (reduce, down) = p.pyramid_groups(device, b, depth);
        let test = p.test_group(device, b, frame.origins);
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("occlusion second"),
            timestamp_writes: None,
        });
        for (i, level) in b.levels().iter().enumerate() {
            let offset = [i as u32 * buffers::LEVEL_STRIDE];
            if i == 0 {
                pass.set_pipeline(p.reduce(depth.samples));
                pass.set_bind_group(0, &reduce, &offset);
            } else {
                pass.set_pipeline(&p.down);
                pass.set_bind_group(0, &down, &offset);
            }
            pass.dispatch_workgroups(level.size[0].div_ceil(8), level.size[1].div_ceil(8), 1);
        }
        pass.set_pipeline(&p.test);
        pass.set_bind_group(0, &test, &[]);
        pass.dispatch_workgroups(b.count().div_ceil(GROUP), 1, 1);
        drop(pass);
        b.second.clone()
    }
}

#[cfg(test)]
mod tests;
