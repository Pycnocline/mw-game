//! 场景通道的开启方式，以及附加通道要画的倒影。

use crate::effect::MirrorView;
use crate::pipeline::depth_attachment;
use crate::targets::Targets;
use crate::voxel::VoxelRenderer;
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

/// 附加通道能画的水中倒影。镜头在水里时倒影朝下看，附加通道不画。
pub(super) fn mirror_views(v: &VoxelRenderer) -> Vec<MirrorView> {
    v.planar_views()
        .filter(|(_, at)| at.eye.y < at.cut)
        .map(|(index, at)| MirrorView {
            index,
            eye_proj: at.eye_proj,
            eye: at.eye,
            surface: at.cut,
            size: at.size,
        })
        .collect()
}
