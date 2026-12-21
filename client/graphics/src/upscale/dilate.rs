//! 运动贴图的前景扩张。`wgpu-ffx` 的累积一步直接读输入的运动贴图，没有用它自己扩张过的
//! 那份，边缘会出锯齿；这里先扩张一遍再交给它。
use crate::targets::MOTION;
use wgpu::*;

pub struct Dilate {
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
}

impl Dilate {
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(include_wgsl!("dilate.wgsl"));
        let entry = |binding, sample_type| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("dilate motion"),
            entries: &[
                entry(0, TextureSampleType::Float { filterable: false }),
                entry(1, TextureSampleType::Depth),
            ],
        });
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("dilate motion"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("dilate motion"),
            layout: Some(&pipelines),
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(MOTION.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        Self { layout, pipeline }
    }

    pub fn record(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        motion: &Texture,
        depth: &Texture,
        out: &Texture,
    ) {
        let [motion, depth, out] = [motion, depth, out].map(|t| t.create_view(&Default::default()));
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("dilate motion"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&motion),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&depth),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("dilate motion"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: &out,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
