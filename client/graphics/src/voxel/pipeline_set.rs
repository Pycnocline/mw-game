//! 随着色器包、颜色格式和采样数变化的一组管线。整组新建、整组替换，不碰区块网格和贴图，
//! 所以换着色器包或画面设置都不必重传世界。[`Layouts`] 可以复制到工作线程，在后台编译。
use super::pack::ShaderPack;
use super::shadow::Shadow;
use crate::pipeline::{Output, DEPTH};
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

/// 区块顶点的字段：位置、法线与贴图坐标、贴图编号与光照。
const ATTRIBUTES: [VertexAttribute; 3] =
    vertex_attr_array![0 => Float32x3, 1 => Uint8x4, 2 => Uint8x4];

/// 区块顶点缓冲的布局。
pub(crate) const VERTICES: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: VERTEX_BYTES as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
};

/// 一套着色器包在一种输出上的全部管线。
pub(crate) struct PipelineSet {
    pub opaque: RenderPipeline,
    pub translucent: RenderPipeline,
    pub sky: RenderPipeline,
    /// 只写深度的阴影管线，低档和高档才有。
    pub shadow: Option<RenderPipeline>,
    /// 着色器是否要把显示空间颜色换算后再写。
    pub srgb: bool,
}

/// 各管线共用的绑定布局，与包和输出无关。
#[derive(Clone)]
pub(crate) struct Layouts {
    sky: PipelineLayout,
    base: PipelineLayout,
    shadowed: PipelineLayout,
    shadow: BindGroupLayout,
}

impl Layouts {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        tiles: &BindGroupLayout,
        origins: &BindGroupLayout,
        shadow: BindGroupLayout,
    ) -> Self {
        let layout = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let all = [Some(globals), Some(tiles), Some(origins), Some(&shadow)];
        Self {
            sky: layout(&all[..1]),
            base: layout(&all[..3]),
            shadowed: layout(&all),
            shadow,
        }
    }

    /// 低档和高档要用的阴影图，基础档没有。
    pub fn shadow_map(&self, device: &Device, pack: &ShaderPack) -> Option<Shadow> {
        let (size, radius) = pack.tier.shadow_map()?;
        Some(super::shadow::create(device, &self.shadow, size, radius))
    }

    /// 编译整组管线。着色器有错时返回原因，不影响正在用的那组。
    pub fn build(
        &self,
        device: &Device,
        pack: &ShaderPack,
        output: Output,
    ) -> Result<PipelineSet, String> {
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("voxel"),
            source: ShaderSource::Wgsl(pack.source.as_str().into()),
        });
        let shadowed = pack.tier.shadow_map().is_some();
        let world = if shadowed { &self.shadowed } else { &self.base };
        let make = |label, layout, vs, fs, blend: bool, sky: bool| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers: if sky { &[] } else { &[VERTICES] },
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: (!blend && !sky).then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!blend && !sky),
                    depth_compare: Some(if sky {
                        CompareFunction::Always
                    } else {
                        CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: output.samples,
                    ..Default::default()
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[Some(ColorTargetState {
                        format: output.format,
                        blend: blend.then_some(BlendState::ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let set = PipelineSet {
            opaque: make("voxel opaque", world, "vs", "opaque", false, false),
            translucent: make("voxel translucent", world, "vs", "translucent", true, false),
            sky: make("voxel sky", &self.sky, "sky_vs", "sky_fs", false, true),
            shadow: shadowed.then(|| super::shadow::pipeline(device, &module, &self.base)),
            srgb: output.format.is_srgb(),
        };
        match pollster::block_on(validation.pop()) {
            Some(e) => Err(e.to_string()),
            None => Ok(set),
        }
    }
}
