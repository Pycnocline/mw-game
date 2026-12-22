//! 自研超分里的一步全屏绘制。
use wgpu::*;

/// 公共部分拼在每一步的着色器前面。
pub(super) fn assemble(body: &str) -> String {
    [include_str!("common.wgsl"), body].concat()
}

/// 一条全屏管线；公共的参数布局自动拼在着色器前面。
pub struct Step {
    pipeline: RenderPipeline,
}

impl Step {
    pub fn new(device: &Device, label: &str, body: &str, targets: &[TextureFormat]) -> Self {
        let source = assemble(body);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some(label),
            source: ShaderSource::Wgsl(source.into()),
        });
        let targets: Vec<_> = targets.iter().map(|f| Some((*f).into())).collect();
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label),
            layout: None,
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
                targets: &targets,
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        Self { pipeline }
    }

    pub fn draw(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        inputs: &[BindingResource<'_>],
        outputs: &[&TextureView],
    ) {
        let entries: Vec<_> = (0..)
            .zip(inputs)
            .map(|(binding, resource)| BindGroupEntry {
                binding,
                resource: resource.clone(),
            })
            .collect();
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("own upscale"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let attachments: Vec<_> = outputs
            .iter()
            .map(|view| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            })
            .collect();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("own upscale"),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
