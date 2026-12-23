//! 能量光球、光束和水面的蓝光：主通道里叠加发光，各档光影共用。没有要画的就不建管线。
//! 着色器在 `shaders/energy.wgsl`；画什么由调用方给，见 [`mw_scene::voxel::energy`]。
use super::VoxelRenderer;
use crate::pipeline::{Output, DEPTH};
use mw_scene::voxel::energy::EnergyBeam;
use wgpu::*;

pub(super) const SOURCE: &str = concat!(
    include_str!("shaders/frame.wgsl"),
    include_str!("shaders/energy.wgsl")
);
/// 一帧最多画多少段。
const MAX: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Segment {
    from: [f32; 4],
    to: [f32; 4],
    color: [f32; 4],
}

#[derive(Default)]
pub(super) struct Energy {
    segments: Vec<Segment>,
    parts: Option<Parts>,
}

struct Parts {
    module: ShaderModule,
    layout: PipelineLayout,
    buffer: Buffer,
    group: BindGroup,
    pipeline: Option<(Output, RenderPipeline)>,
}

impl Parts {
    fn new(device: &Device, globals: &Buffer) -> Self {
        let entry = |binding, visibility| BindGroupLayoutEntry {
            binding,
            visibility,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("energy"),
            entries: &[
                entry(0, ShaderStages::VERTEX_FRAGMENT),
                entry(1, ShaderStages::VERTEX),
            ],
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("energy"),
            size: (MAX * std::mem::size_of::<Segment>()) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("energy"),
            layout: &group_layout,
            entries: &[
                bind(0, globals.as_entire_binding()),
                bind(1, buffer.as_entire_binding()),
            ],
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("energy"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            layout: device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("energy"),
                bind_group_layouts: &[Some(&group_layout)],
                immediate_size: 0,
            }),
            buffer,
            group,
            pipeline: None,
        }
    }

    fn build(&self, device: &Device, output: Output) -> RenderPipeline {
        // 叠加：只加亮，不挡住后面。
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("energy"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("energy_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: output.samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some("energy_fs"),
                targets: &[Some(ColorTargetState {
                    format: output.format,
                    blend: Some(BlendState {
                        color: add,
                        alpha: add,
                    }),
                    write_mask: ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }
}

impl VoxelRenderer {
    /// 这一帧要画的光球和光束，超过上限的不画。
    pub fn set_energy(&mut self, beams: &[EnergyBeam]) {
        let segments = &mut self.energy.segments;
        segments.clear();
        let local = |p: [f64; 3]| self.origin.local(p.into()).to_array();
        segments.extend(
            beams
                .iter()
                .take(MAX)
                .map(|b| (b, local(b.from), local(b.to)))
                .map(|(b, from, to)| Segment {
                    from: [from[0], from[1], from[2], b.radius],
                    to: [to[0], to[1], to[2], f32::from(u8::from(b.flat))],
                    color: [b.color[0], b.color[1], b.color[2], 0.],
                }),
        );
    }

    /// 备好这一帧的管线和数据，格式变了才重建。
    pub(crate) fn prepare_energy(&mut self, device: &Device, output: Output) {
        if self.energy.segments.is_empty() {
            return;
        }
        let parts = self
            .energy
            .parts
            .get_or_insert_with(|| Parts::new(device, &self.globals));
        let data = bytemuck::cast_slice(&self.energy.segments);
        self.queue.write_buffer(&parts.buffer, 0, data);
        if parts
            .pipeline
            .as_ref()
            .is_none_or(|(was, _)| *was != output)
        {
            parts.pipeline = Some((output, parts.build(device, output)));
        }
    }

    /// 叠加画在半透明区块之后。
    pub(super) fn draw_energy(&self, pass: &mut RenderPass<'_>) {
        let count = self.energy.segments.len() as u32;
        let parts = self.energy.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, (_, pipeline))) = parts.and_then(|p| Some((p, p.pipeline.as_ref()?))) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &parts.group, &[]);
            pass.draw(0..4, 0..count);
        }
    }
}
