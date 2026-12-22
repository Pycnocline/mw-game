//! 场景通道的开启方式，以及区块之前画的固定部分。

use crate::geometry::Batch;
use crate::pipeline::{depth_attachment, PassSet, Passes};
use crate::targets::Targets;
use wgpu::*;

/// 开一个场景渲染通道。`clear`：清屏还是接着画；`last`：是否最后一个（合并多重采样）。
pub(super) fn begin_scene<'e>(
    images: &Targets,
    encoder: &'e mut CommandEncoder,
    single: &TextureView,
    clear: bool,
    last: bool,
    keep_depth: bool,
    queries: Option<&'e QuerySet>,
) -> RenderPass<'e> {
    let keep = |kept: bool| {
        if kept {
            StoreOp::Store
        } else {
            StoreOp::Discard
        }
    };
    // 运动通道和光柱要读深度，其余时候不写回显存。
    let mut depth = depth_attachment(&images.depth.view, keep(keep_depth));
    if let Some(ops) = depth.as_mut().and_then(|d| d.depth_ops.as_mut()) {
        if !clear {
            ops.load = LoadOp::Load;
        }
    }
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("coast"),
        color_attachments: &[Some(RenderPassColorAttachment {
            depth_slice: None,
            view: images.color.as_ref().unwrap_or(single),
            resolve_target: images.color.as_ref().filter(|_| last).map(|_| single),
            ops: Operations {
                load: if clear {
                    LoadOp::Clear(Color::BLACK)
                } else {
                    LoadOp::Load
                },
                store: keep(!last || images.color.is_none()),
            },
        })],
        depth_stencil_attachment: depth,
        occlusion_query_set: queries,
        ..Default::default()
    })
}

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
        pass.set_pipeline(&passes.terrain);
        pass.set_bind_group(0, &p.global, &[]);
        pass.set_bind_group(1, &p.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(pass);
        self.moving.draw(pass);
    }
}
