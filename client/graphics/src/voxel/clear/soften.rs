//! 冰里浑浊，后面的东西看着发糊。底图一级级缩小存在自己的各级里，要多糊就取哪一级。
use wgpu::*;

/// 底图共几级，最糊的一级一个像素盖住 32 个。
pub(super) const LEVELS: u32 = 6;

pub(super) struct Soften {
    pipeline: RenderPipeline,
    sampler: Sampler,
}

/// 一张底图的各级：读上一级的绑定组，和要写的这一级。
pub(super) type Steps = Vec<(BindGroup, TextureView)>;

impl Soften {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("../shaders/top/soften.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("soften"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("soften_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("soften_fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("soften"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self { pipeline, sampler }
    }

    pub fn steps(&self, device: &Device, image: &Texture) -> Steps {
        let level = |k| {
            image.create_view(&TextureViewDescriptor {
                base_mip_level: k,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        (1..image.mip_level_count())
            .map(|k| {
                let group = device.create_bind_group(&BindGroupDescriptor {
                    label: Some("soften"),
                    layout: &self.pipeline.get_bind_group_layout(0),
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: BindingResource::TextureView(&level(k - 1)),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::Sampler(&self.sampler),
                        },
                    ],
                });
                (group, level(k))
            })
            .collect()
    }

    pub fn run(&self, encoder: &mut CommandEncoder, steps: &Steps) {
        for (group, view) in steps {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("soften"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::BLACK),
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
