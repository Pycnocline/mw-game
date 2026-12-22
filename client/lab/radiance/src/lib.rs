//! 实验：稀疏探针加分裂光线的间接光，做法参考公开论文 arXiv 2607.20384，代码自写。
//!
//! 每帧：为看得见的表面登记稀疏探针，从表面发射线并按命中距离分摊到各级，从远到近合并，
//! 折成六个轴向的受光后叠到画面上。只加方块表面之间的反弹光和发光方块的光，
//! 天光仍由原来的着色器算。只依赖渲染器公开的 [`mw_graphics::effect`] 和
//! [`mw_graphics::grid`]。
#![warn(missing_docs)]

mod buffers;
mod feed;
mod pipelines;

pub use feed::Feed;

use buffers::Buffers;
use mw_graphics::effect::{SceneEffect, SceneInputs};
use mw_graphics::grid::VoxelGrid;
use pipelines::Pipelines;
use wgpu::{
    CommandEncoder, ComputePassDescriptor, Device, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDescriptor, StoreOp,
};

/// 实验编号，和清单里的一致。
pub const ID: &str = "radiance-cascades";

/// 间接光通道。
pub struct Radiance {
    grid: VoxelGrid,
    buffers: Buffers,
    pipelines: Option<Pipelines>,
    feed: Feed,
    frame: u32,
}

impl Radiance {
    /// 建网格和缓冲。区块数据经 `feed` 送进来。
    pub fn new(device: &Device, feed: Feed) -> Self {
        Self {
            grid: VoxelGrid::new(device),
            buffers: Buffers::new(device),
            pipelines: None,
            feed,
            frame: 0,
        }
    }
}

impl SceneEffect for Radiance {
    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        self.feed.drain(queue, &mut self.grid);
        if !self.pipelines.as_ref().is_some_and(|p| p.fits(scene)) {
            self.pipelines = Some(Pipelines::new(
                device,
                scene.samples,
                scene.format,
                scene.linear,
            ));
        }
        let Some(p) = &self.pipelines else {
            return;
        };
        self.frame = self.frame.wrapping_add(1);
        let b = &self.buffers;
        b.begin(queue, encoder, scene, self.frame);
        let groups = p.groups(device, b, &self.grid, scene.depth);
        let pixels = scene.size.map(|v| v.div_ceil(2).div_ceil(8));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("radiance"),
            timestamp_writes: None,
        });
        for (pipeline, group) in [(&p.insert, &groups.insert), (&p.trace, &groups.trace)] {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(pixels[0], pixels[1], 1);
        }
        for level in (0..p.merge.len()).rev() {
            pass.set_pipeline(&p.merge[level]);
            pass.set_bind_group(0, &groups.merge[level], &[]);
            pass.dispatch_workgroups(buffers::BINS / 64, 1, 1);
        }
        pass.set_pipeline(&p.irradiance);
        pass.set_bind_group(0, &groups.irradiance, &[]);
        pass.dispatch_workgroups(buffers::PROBES_0 / 64, 1, 1);
        drop(pass);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("radiance composite"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: scene.color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&p.composite);
        pass.set_bind_group(0, &groups.composite, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        b.keep(encoder);
    }
}
