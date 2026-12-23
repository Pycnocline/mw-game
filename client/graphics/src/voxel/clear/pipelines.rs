//! 冰和玻璃的绑定布局和管线。画的先后见 `../clear.rs`。
use super::MARKS;
use crate::pipeline::{Output, DEPTH};
use crate::voxel::{deferred, pack::ShaderPack, pipeline_set::VERTICES, spaces::PLACE_BINDING};
use wgpu::*;

pub(super) use crate::voxel::water::pipelines::LIGHT;

/// 着色器里写死同样的编号，让开水面在同一组里用的那些。
pub(super) const MARKS_BINDING: u32 = 12;
pub(super) const MEDIA_BINDING: u32 = 13;

/// 着色器里带这个记号的行只在显卡支持双源混合时留下。
const DUAL: &str = "// 双源";
/// 带这个记号的行只在不支持时留下。
const SINGLE: &str = "// 单源";

pub(crate) struct ClearPipelines {
    /// 记下最近的冰背面和水面有多远。
    pub marks: RenderPipeline,
    /// 水后面、水前面各两条：先画后面那块冰，再画最近的那块。
    pub drawn: [[RenderPipeline; 2]; 2],
    /// 透过去的光能不能按颜色各留几成。
    pub dual: bool,
    /// 补写冰表面的深度和受光。
    pub settle: RenderPipeline,
}

/// 透过冰和玻璃的光按颜色各留几成，要双源混合才能一次画完。不支持的显卡上最近的一层
/// 自己读后面的颜色来乘，更远的只按亮度留。
pub(in crate::voxel) fn source(device: &Device, source: &str) -> String {
    prepare(
        device.features().contains(Features::DUAL_SOURCE_BLENDING),
        source,
    )
}

/// `dual` 是显卡支不支持双源混合。
fn prepare(dual: bool, source: &str) -> String {
    let unwanted = if dual { SINGLE } else { DUAL };
    let lines = source.lines().filter(|l| !l.ends_with(unwanted));
    let kept: String = lines.flat_map(|l| [l, "\n"]).collect();
    if dual {
        format!("enable dual_source_blending;\n{kept}")
    } else {
        kept.replace("@blend_src(0) ", "")
    }
}

impl ShaderPack {
    /// 真正交给显卡的写法。`dual` 是显卡支不支持双源混合，不支持时换成简单些的混合。
    pub fn compiled(&self, dual: bool) -> String {
        prepare(dual, &self.source)
    }
}

/// 第 2 组。片元阶段最多绑 16 张贴图，别的组已经占了 13 张。
pub(in crate::voxel) fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, visibility, ty| BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let texture = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let float = TextureSampleType::Float { filterable: true };
    let uniform = buffer(BufferBindingType::Uniform);
    let origins = buffer(BufferBindingType::Storage { read_only: true });
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    let both = ShaderStages::VERTEX_FRAGMENT;
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("clear"),
        entries: &[
            entry(0, ShaderStages::VERTEX, origins),
            entry(1, ShaderStages::FRAGMENT, texture(float)),
            entry(2, ShaderStages::FRAGMENT, texture(TextureSampleType::Depth)),
            entry(4, ShaderStages::FRAGMENT, sampler),
            entry(PLACE_BINDING, both, uniform),
            entry(MARKS_BINDING, ShaderStages::FRAGMENT, texture(float)),
            entry(MEDIA_BINDING, both, uniform),
        ],
    })
}

pub(in crate::voxel) fn pipelines(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    output: Output,
) -> ClearPipelines {
    let make = |(vs, fs), format, color: Option<(BlendFactor, BlendOperation)>, write: bool| {
        let one = |factor, operation| BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: factor,
            operation,
        };
        let keep = BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        let blend = color.map(|(factor, operation)| BlendState {
            color: one(factor, operation),
            alpha: keep,
        });
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(layout),
            vertex: VertexState {
                module,
                entry_point: Some(vs),
                buffers: &[VERTICES],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module,
                entry_point: Some(fs),
                targets: &[Some(ColorTargetState {
                    format,
                    blend,
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    };
    let dual = device.features().contains(Features::DUAL_SOURCE_BLENDING);
    let through = if dual {
        BlendFactor::Src1
    } else {
        BlendFactor::OneMinusSrcAlpha
    };
    let over = Some((through, BlendOperation::Add));
    let nearest = Some((BlendFactor::One, BlendOperation::Min));
    let drawn = |fs| make(("thick_vs", fs), output.format, over, false);
    ClearPipelines {
        dual,
        marks: make(("marks_vs", "marks_fs"), MARKS, nearest, false),
        drawn: [
            ["thick_beyond_far", "thick_beyond_near"].map(drawn),
            ["thick_before_far", "thick_before_near"].map(drawn),
        ],
        settle: make(
            ("thick_vs", "settle_fs"),
            deferred::LAYERS[LIGHT],
            None,
            true,
        ),
    }
}
