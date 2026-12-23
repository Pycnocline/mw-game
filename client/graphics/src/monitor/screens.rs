//! 把画面贴到屏上：每块屏一个四边形，没有信号的画雪花。

use crate::effect::FrameInputs;
use crate::pipeline::DEPTH;
use bytemuck::{Pod, Zeroable};
use mw_scene::voxel::monitor::Monitor;
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    /// 以视点为原点的视图投影矩阵。
    eye_proj: [f32; 16],
    /// 左上、右上、左下、右下，相对视点。
    corners: [[f32; 4]; 4],
    /// 贴图上取的范围 [左, 上, 右, 下]。
    uv: [f32; 4],
    /// x：有没有画面；y：目标是不是线性亮度；z：换帧用的数。
    flags: [f32; 4],
}

#[derive(Default)]
pub(super) struct Screens {
    /// 管线和它配的输出。
    pipeline: Option<((TextureFormat, u32), RenderPipeline)>,
    sampler: Option<Sampler>,
    blank: Option<TextureView>,
    /// 每块屏一组绑定。
    quads: Vec<BindGroup>,
    ticks: u32,
}

impl Screens {
    pub fn prepare<'a, 'b>(
        &mut self,
        device: &Device,
        queue: &Queue,
        frame: &FrameInputs,
        screens: impl Iterator<Item = &'a Monitor>,
        image: impl Fn(&Monitor) -> Option<&'b TextureView>,
    ) {
        self.ticks = self.ticks.wrapping_add(1);
        let output = (frame.format, frame.samples);
        if self.pipeline.as_ref().is_none_or(|(o, _)| *o != output) {
            self.pipeline = Some((output, pipeline(device, output)));
        }
        let Some((_, pipeline)) = &self.pipeline else {
            return;
        };
        let layout = pipeline.get_bind_group_layout(0);
        let sampler = self.sampler.get_or_insert_with(|| {
            device.create_sampler(&SamplerDescriptor {
                label: Some("monitor"),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        });
        let blank = self.blank.get_or_insert_with(|| blank(device));
        self.quads.clear();
        for screen in screens {
            let picture = image(screen);
            let corners = screen.corners(frame.origin).map(|p| {
                let p = p - frame.eye;
                [p.x, p.y, p.z, 1.]
            });
            let uniform = Uniform {
                eye_proj: frame.eye_proj.to_cols_array(),
                corners,
                uv: screen.uv(),
                flags: [
                    f32::from(u8::from(picture.is_some())),
                    f32::from(u8::from(frame.linear)),
                    // 雪花每四帧换一次。
                    (self.ticks / 4 % 64) as f32,
                    0.,
                ],
            };
            let buffer = device.create_buffer(&BufferDescriptor {
                label: Some("monitor screen"),
                size: std::mem::size_of::<Uniform>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&uniform));
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("monitor screen"),
                layout: &layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(picture.unwrap_or(blank)),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(sampler),
                    },
                ],
            });
            self.quads.push(group);
        }
    }

    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        let Some((_, pipeline)) = self.pipeline.as_ref().filter(|_| !self.quads.is_empty()) else {
            return;
        };
        pass.set_pipeline(pipeline);
        for group in &self.quads {
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

/// 没有画面时绑着的 1×1 贴图，着色器不读它。
fn blank(device: &Device) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("monitor blank"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn pipeline(device: &Device, (format, samples): (TextureFormat, u32)) -> RenderPipeline {
    let module = device.create_shader_module(include_wgsl!("screen.wgsl"));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("monitor screen"),
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(format.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}
