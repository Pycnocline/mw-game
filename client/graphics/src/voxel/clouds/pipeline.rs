//! 画云图、云影和环境贴图的管线：一个盖满全屏的三角形，没有顶点数据和深度。
use wgpu::*;

/// 全屏画一张云图或环境贴图。
pub(in crate::voxel) fn cloud_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    entry: &str,
    formats: &[TextureFormat],
) -> RenderPipeline {
    let targets: Vec<_> = formats.iter().map(|f| Some((*f).into())).collect();
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("clouds"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("sky_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some(entry),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}
