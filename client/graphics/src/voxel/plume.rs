//! 冷却塔白汽：半透明区块之后画的软面片，各档光影共用。没有要画的就不建管线。
//! 着色器在 `shaders/plume.wgsl`；哪里冒、多浓由调用方给，见 [`mw_scene::voxel::plume`]。
use super::VoxelRenderer;
use crate::pipeline::{Output, DEPTH};
use mw_scene::voxel::plume::{Plume, PlumeFade};
use wgpu::*;

pub(super) const SOURCE: &str = concat!(
    include_str!("shaders/frame.wgsl"),
    include_str!("shaders/plume.wgsl")
);
/// 一帧最多画多少处，和着色器里的数组一样长。
const MAX: usize = 16;
/// 每处几团，和着色器里的 `PUFFS` 一样。
const PUFFS: u32 = 44;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Mouth {
    at: [f32; 4],
    info: [f32; 4],
}

#[derive(Default)]
pub(super) struct Plumes {
    fade: PlumeFade,
    mouths: Vec<Mouth>,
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
            label: Some("plume"),
            entries: &[
                entry(0, ShaderStages::VERTEX_FRAGMENT),
                entry(1, ShaderStages::VERTEX),
            ],
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("plume"),
            size: (MAX * std::mem::size_of::<Mouth>()) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("plume"),
            layout: &group_layout,
            entries: &[
                bind(0, globals.as_entire_binding()),
                bind(1, buffer.as_entire_binding()),
            ],
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("plume"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            layout: device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("plume"),
                bind_group_layouts: &[Some(&group_layout)],
                immediate_size: 0,
            }),
            buffer,
            group,
            pipeline: None,
        }
    }

    fn build(&self, device: &Device, output: Output) -> RenderPipeline {
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("plume"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("plume_vs"),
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
                entry_point: Some("plume_fs"),
                targets: &[Some(ColorTargetState {
                    format: output.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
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
    /// 这一帧冒汽的地方；停着的也给，浓淡为 0，好让它慢慢散。`dt` 是离上一帧的秒数。
    pub fn set_plumes(&mut self, plumes: &[Plume], dt: f32) {
        self.plumes.fade.step(plumes, dt);
        let shown = self.plumes.fade.shown().take(MAX).map(|p| {
            let at = self.origin.local(p.mouth.into());
            Mouth {
                at: at.extend(p.radius).to_array(),
                info: [p.strength, 0., 0., 0.],
            }
        });
        self.plumes.mouths = shown.collect();
    }

    /// 立即清空所有白汽及其淡出状态（退出世界返回标题或性能页时用）。
    pub fn clear_plumes(&mut self) {
        self.plumes.fade = Default::default();
        self.plumes.mouths.clear();
    }

    /// 备好这一帧的管线和数据，格式变了才重建。
    pub(crate) fn prepare_plumes(&mut self, device: &Device, output: Output) {
        if self.plumes.mouths.is_empty() {
            return;
        }
        let parts = self
            .plumes
            .parts
            .get_or_insert_with(|| Parts::new(device, &self.globals));
        let data = bytemuck::cast_slice(&self.plumes.mouths);
        self.queue.write_buffer(&parts.buffer, 0, data);
        if parts
            .pipeline
            .as_ref()
            .is_none_or(|(was, _)| *was != output)
        {
            parts.pipeline = Some((output, parts.build(device, output)));
        }
    }

    /// 画在半透明区块之后、能量光束之前。
    pub(super) fn draw_plumes(&self, pass: &mut RenderPass<'_>) {
        let count = self.plumes.mouths.len() as u32 * PUFFS;
        let parts = self.plumes.parts.as_ref().filter(|_| count > 0);
        if let Some((parts, (_, pipeline))) = parts.and_then(|p| Some((p, p.pipeline.as_ref()?))) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &parts.group, &[]);
            pass.draw(0..4, 0..count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{pack::ShaderPack, textures::TileSet};
    use crate::Renderer;

    #[test]
    fn clear_plumes_drops_fade_and_mouths_immediately() {
        let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
            return;
        };
        gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
            .expect("着色器包");
        let (voxels, _) = gpu.voxels().expect("voxel renderer");
        voxels.set_plumes(
            &[Plume {
                mouth: [0.0, 80.0, 0.0],
                radius: 4.0,
                strength: 1.0,
            }],
            1.0,
        );
        assert!(!voxels.plumes.mouths.is_empty());

        voxels.clear_plumes();
        assert!(voxels.plumes.mouths.is_empty());
        assert_eq!(voxels.plumes.fade.shown().count(), 0);
    }
}
