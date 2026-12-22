//! 区块渲染的长期资源：布局、全局量、贴图数组和原点缓冲，换着色器包或输出格式时都保留。
//! 随包和输出格式变化的管线在 [`super::pipeline_set`]。
use super::heavens::{self, Heavens};
use super::pack::ShaderPack;
use super::pipeline_set::{Layouts, PipelineSet};
use super::shadow::{self, Shadow};
use super::textures::{TileArray, TileSet};
use super::{Globals, INITIAL_DRAWN_CAP, ORIGIN_BYTES};
use crate::pipeline::Output;
use wgpu::*;

pub(super) struct Built {
    pub layouts: Layouts,
    pub pipelines: PipelineSet,
    pub globals: Buffer,
    pub lens: Buffer,
    pub heavens: Heavens,
    pub origins: Buffer,
    pub origin_layout: BindGroupLayout,
    pub dynamic_origin_group: BindGroup,
    /// 静止世界的摆放。
    pub rest: Buffer,
    pub groups: [BindGroup; 3],
    pub tiles: TileArray,
    pub shadow: Option<Shadow>,
}

pub(super) fn build(
    device: &Device,
    queue: &Queue,
    output: Output,
    tiles: &TileSet,
    pack: &ShaderPack,
) -> Result<Built, String> {
    let validation = device.push_error_scope(ErrorFilter::Validation);
    let uniform = |binding: u32, dynamic: bool, stage: ShaderStages| BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    };
    let both = ShaderStages::VERTEX_FRAGMENT;
    let layout_of = |entries: &[BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries,
        })
    };
    let mut first = vec![uniform(0, false, both), uniform(1, false, both)];
    first.extend(heavens::layout_entries());
    let globals_layout = layout_of(&first);
    let tiles_layout = layout_of(&[
        BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 1,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        },
    ]);
    let origin_layout = origin_layout(device);
    let globals = device.create_buffer(&BufferDescriptor {
        label: Some("voxel globals"),
        size: std::mem::size_of::<Globals>() as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let lens = device.create_buffer(&BufferDescriptor {
        label: Some("voxel lens"),
        size: std::mem::size_of::<crate::view::Rays>() as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let origins = device.create_buffer(&BufferDescriptor {
        label: Some("chunk origins"),
        size: ORIGIN_BYTES * INITIAL_DRAWN_CAP as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let dynamic_origin = device.create_buffer(&BufferDescriptor {
        label: Some("dynamic zero origin"),
        size: ORIGIN_BYTES,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&dynamic_origin, 0, bytemuck::cast_slice(&[0.0f32; 4]));
    let rest = super::spaces::place_buffer(device, queue);
    let origin_group =
        |origins| super::gpu_buf::origin_bind_group(device, &origin_layout, origins, &rest);
    let dynamic_origin_group = origin_group(&dynamic_origin);
    let array = TileArray::new(device, queue, tiles);
    let heavens = Heavens::new(device);
    let mut first = vec![
        BindGroupEntry {
            binding: 0,
            resource: globals.as_entire_binding(),
        },
        BindGroupEntry {
            binding: 1,
            resource: lens.as_entire_binding(),
        },
    ];
    first.extend(heavens.entries());
    let groups = [
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &globals_layout,
            entries: &first,
        }),
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &tiles_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&array.view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&array.sampler),
                },
            ],
        }),
        origin_group(&origins),
    ];
    let layouts = Layouts::new(
        device,
        &globals_layout,
        &tiles_layout,
        &origin_layout,
        shadow::layout(device),
    );
    let pipelines = layouts.build(device, pack, output);
    let shadow = layouts.shadow_map(device, queue, pack);
    if let Some(e) = pollster::block_on(validation.pop()) {
        return Err(e.to_string());
    }
    Ok(Built {
        layouts,
        pipelines: pipelines?,
        globals,
        lens,
        heavens,
        origins,
        origin_layout,
        dynamic_origin_group,
        rest,
        groups,
        tiles: array,
        shadow,
    })
}

/// 区块原点缓冲和格子摆放的绑定布局。
pub(crate) fn origin_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::VERTEX,
        ty: BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("chunk origins"),
        entries: &[
            entry(0, BufferBindingType::Storage { read_only: true }),
            entry(super::spaces::PLACE_BINDING, BufferBindingType::Uniform),
        ],
    })
}
