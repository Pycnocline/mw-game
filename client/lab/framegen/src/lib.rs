//! 插帧实验：按运动信息把刚画完的一帧往前推半个间隔，不等下一帧，所以不压后真实帧。
//!
//! 两步计算加一步绘制，只用核心规范的功能，各图形后端通用：
//!
//! 1. `land`：每个像素按自己的运动外推到落点，落点上只留最近的深度；
//! 2. `claim`：深度与落点一致的像素把自己的运动写进去；
//! 3. `fs`：每个输出像素取落点上的运动，回到真实帧取颜色。没有像素落到的地方是刚露出来的背景，
//!    延伸旁边最远那个表面的颜色。
//!
//! 已知简化：假定下半个间隔里运动不变，突然转向时那一张会偏；倒影、影子和半透明跟着所在表面走；
//! 画面边缘露出的部分只能延伸边缘颜色。
#![warn(missing_docs)]

use bytemuck::{Pod, Zeroable};
use mw_graphics::framegen::{FrameGenerator, GenerateInputs};
use wgpu::*;

/// 实验编号，和清单里的一致。
pub const ID: &str = "frame-generation";

/// 与 `shader.wgsl` 的 `Params` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    render: [u32; 2],
    display: [f32; 2],
    ahead: f32,
    pad: f32,
}

/// 落点上的深度和运动，每个绘制像素各四字节。
struct Landed {
    render: [u32; 2],
    depths: Buffer,
    motions: Buffer,
}

/// 按运动外推的生成器。
pub struct Extrapolator {
    module: ShaderModule,
    land: ComputePipeline,
    claim: ComputePipeline,
    draw: Option<(TextureFormat, RenderPipeline)>,
    params: Buffer,
    sampler: Sampler,
    landed: Option<Landed>,
}

impl Extrapolator {
    /// 编译计算步骤；绘制步骤等知道窗口格式后再编译。
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(include_wgsl!("shader.wgsl"));
        let compute = |name| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            land: compute("land"),
            claim: compute("claim"),
            draw: None,
            params: device.create_buffer(&BufferDescriptor {
                label: Some("frame generation"),
                size: size_of::<Params>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            landed: None,
            module,
        }
    }

    fn pipeline(&self, device: &Device, format: TextureFormat) -> RenderPipeline {
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("frame generation"),
            layout: None,
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some("fs"),
                targets: &[Some(format.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }
}

impl Landed {
    fn new(device: &Device, render: [u32; 2]) -> Self {
        let buffer = |label| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: u64::from(render[0]) * u64::from(render[1]) * 4,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            render,
            depths: buffer("landed depth"),
            motions: buffer("landed motion"),
        }
    }
}

impl FrameGenerator for Extrapolator {
    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        i: &GenerateInputs<'_>,
        out: &TextureView,
    ) -> Result<(), String> {
        if self.landed.as_ref().is_none_or(|l| l.render != i.render) {
            self.landed = Some(Landed::new(device, i.render));
        }
        if self.draw.as_ref().is_none_or(|(f, _)| *f != i.format) {
            self.draw = Some((i.format, self.pipeline(device, i.format)));
        }
        let (Some(landed), Some((_, draw))) = (&self.landed, &self.draw) else {
            return Err("插帧的贴图没有备好".into());
        };
        let params = Params {
            render: i.render,
            display: i.display.map(|v| v as f32),
            ahead: i.ahead,
            pad: 0.,
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        encoder.clear_buffer(&landed.depths, 0, None);
        let bound = |binding, resource| BindGroupEntry { binding, resource };
        let group = |layout: BindGroupLayout, entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("frame generation"),
                layout: &layout,
                entries,
            })
        };
        let params = bound(0, self.params.as_entire_binding());
        let depth = bound(1, BindingResource::TextureView(i.depth));
        let motion = bound(2, BindingResource::TextureView(i.motion));
        let depths = bound(3, landed.depths.as_entire_binding());
        let motions = bound(4, landed.motions.as_entire_binding());
        let groups = [
            group(
                self.land.get_bind_group_layout(0),
                &[
                    params.clone(),
                    depth.clone(),
                    motion.clone(),
                    depths.clone(),
                ],
            ),
            group(
                self.claim.get_bind_group_layout(0),
                &[
                    params.clone(),
                    depth,
                    motion,
                    depths.clone(),
                    motions.clone(),
                ],
            ),
        ];
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("frame generation"),
                timestamp_writes: None,
            });
            for (pipeline, group) in [&self.land, &self.claim].into_iter().zip(&groups) {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                let [x, y] = i.render.map(|v| v.div_ceil(8));
                pass.dispatch_workgroups(x, y, 1);
            }
        }
        let group = group(
            draw.get_bind_group_layout(0),
            &[
                params,
                depths,
                motions,
                bound(5, BindingResource::TextureView(i.color)),
                bound(6, BindingResource::Sampler(&self.sampler)),
            ],
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("frame generation"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: out,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(draw);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}
