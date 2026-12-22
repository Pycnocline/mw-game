//! 水面通道的绑定布局和管线。画的先后见 `../water.rs`。
use crate::pipeline::{Output, DEPTH};
use crate::voxel::{deferred, parts::INSTANCES, pipeline_set, spaces::PLACE_BINDING};
use wgpu::*;

use super::{far, sunk};

/// 几何贴图里记着天光和方块光的那一层。水面画完后改写成水面自己的，雾才不会按水底的明暗算。
pub(super) const LIGHT: usize = 2;

/// 水面通道的管线。
pub(crate) struct WaterPipelines {
    pub surface: RenderPipeline,
    /// 加载范围之外的海。
    pub far: RenderPipeline,
    pub first: RenderPipeline,
    pub last: RenderPipeline,
    /// 镜头在水里时全屏加上水的颜色。
    pub sunk: RenderPipeline,
    /// 平面倒影里的不透明方块和会动的部件，写几何贴图。
    pub planar: [RenderPipeline; 2],
}

/// 第 2 组：区块原点，加上水要读的贴图。
pub(in crate::voxel) fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: match binding {
            0 => ShaderStages::VERTEX,
            5 | PLACE_BINDING => ShaderStages::VERTEX_FRAGMENT,
            _ => ShaderStages::FRAGMENT,
        },
        ty,
        count: None,
    };
    let texture = |sample_type, view_dimension| BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let flat = TextureViewDimension::D2;
    let float = TextureSampleType::Float { filterable: true };
    let buffer = |ty| BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("water"),
        entries: &[
            entry(0, buffer(BufferBindingType::Storage { read_only: true })),
            entry(1, texture(float, flat)),
            entry(2, texture(TextureSampleType::Depth, flat)),
            entry(3, texture(float, TextureViewDimension::D2Array)),
            entry(4, BindingType::Sampler(SamplerBindingType::Filtering)),
            entry(5, buffer(BufferBindingType::Uniform)),
            entry(6, texture(TextureSampleType::Depth, flat)),
            entry(PLACE_BINDING, buffer(BufferBindingType::Uniform)),
            entry(8, buffer(BufferBindingType::Uniform)),
            // 片元阶段最多能绑 16 张贴图，两张倒影叠成一张，省出两个位置。
            entry(9, texture(float, TextureViewDimension::D2Array)),
            entry(
                10,
                texture(TextureSampleType::Depth, TextureViewDimension::D2Array),
            ),
            entry(11, texture(float, flat)),
        ],
    })
}

/// `solid` 是写几何贴图的布局，画倒影用；其余三条用 `layout`，它的第 2 组换成水面那组。
pub(in crate::voxel) fn pipelines(
    device: &Device,
    module: &ShaderModule,
    [solid, layout]: [&PipelineLayout; 2],
    output: Output,
) -> WaterPipelines {
    let make = |vs, fs, solid: bool| {
        let color = ColorTargetState {
            format: output.format,
            blend: (!solid).then_some(BlendState::ALPHA_BLENDING),
            // 半透明的面不改 a，远景通道拿它标出海面。
            write_mask: if solid {
                ColorWrites::ALL
            } else {
                ColorWrites::COLOR
            },
        };
        // 水面另外写下自己受的天光和方块光。
        let both = [Some(color), Some(deferred::LAYERS[LIGHT].into())];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(fs),
            layout: Some(layout),
            vertex: VertexState {
                module,
                entry_point: Some(vs),
                buffers: &[pipeline_set::VERTICES],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(solid),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module,
                entry_point: Some(fs),
                targets: if solid { &both } else { &both[..1] },
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    };
    WaterPipelines {
        surface: make("water_vs", "water_fs", true),
        far: far::pipeline(device, module, layout, output),
        first: make("clear_vs", "clear_first", false),
        last: make("clear_vs", "clear_last", false),
        sunk: sunk::pipeline(device, module, layout, output),
        planar: [
            ("solid_vs", &[pipeline_set::VERTICES][..]),
            ("part_solid_vs", &[pipeline_set::VERTICES, INSTANCES]),
        ]
        .map(|(vs, buffers)| {
            deferred::solid_pipeline(device, module, solid, (vs, "planar_fs"), buffers)
        }),
    }
}
