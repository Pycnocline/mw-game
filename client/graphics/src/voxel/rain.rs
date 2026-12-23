//! 雨：主通道最后画的雨丝和水花，各档光影共用。没下雨时不建管线，也不画。
//! 着色器在 `shaders/rain.wgsl`；各列能淋到哪里由调用方给，见 [`mw_scene::voxel::rain`]。
use super::{effects::Effects, pack::Tier, VoxelRenderer};
use crate::pipeline::{Output, DEPTH};
use crate::targets::{MOTION, REACTIVE};
use mw_scene::voxel::rain::{RainCover, SIDE};
use wgpu::*;

pub(super) const SOURCE: &str = concat!(
    include_str!("shaders/frame.wgsl"),
    include_str!("shaders/rain.wgsl")
);
/// 最大的雨画多少个实例，其中五分之一是水花。
const DROPS: f32 = 10240.;
/// 风把雨丝吹斜的比例，沿 x 和 z。
const WIND: [f32; 2] = [0.09, 0.05];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    info: [f32; 4],
    cover: [f32; (SIDE * SIDE) as usize],
    snow: [u32; SIDE as usize],
}

#[derive(Default)]
pub(super) struct Rain {
    amount: f32,
    /// 最高档的雨丝又细又密。
    fine: bool,
    /// 管线建好之前先存着的高度。
    pending: Option<RainCover>,
    parts: Option<Parts>,
}

struct Parts {
    module: ShaderModule,
    layout: PipelineLayout,
    buffer: Buffer,
    group: BindGroup,
    color: Option<(Output, RenderPipeline)>,
    mask: Option<RenderPipeline>,
}

/// 雨云从哪个高度到哪个高度，格，和各档云的着色器一致。标准档不画云层，没有云上云下。
fn rain_cloud(tier: Tier) -> Option<[f32; 2]> {
    match tier {
        Tier::Baseline => None,
        Tier::Low => Some([192., 197.]),
        // 高档以上的云顶高低不平，铺满天的那层幕到这里为止。
        Tier::High | Tier::Top => Some([250., 352.]),
    }
}

/// 镜头在 `height` 格高时雨还剩几成：钻进云里逐渐变稀，出了云顶就没有。
fn rain_left(tier: Tier, height: f32) -> f32 {
    let Some([low, high]) = rain_cloud(tier) else {
        return 1.;
    };
    let t = ((height - low) / (high - low)).clamp(0., 1.);
    1. - t * t * (3. - 2. * t)
}

impl Rain {
    fn count(&self) -> u32 {
        let dense = if self.fine { 3.4 } else { 1. };
        (self.amount * DROPS * dense) as u32
    }

    /// 雨丝是平常的几倍粗。
    fn width(&self) -> f32 {
        if self.fine {
            0.55
        } else {
            1.
        }
    }
}

impl Parts {
    fn new(device: &Device, globals: &Buffer) -> Self {
        let size = std::mem::size_of::<Uniform>() as u64;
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
            label: Some("rain"),
            entries: &[
                entry(0, ShaderStages::VERTEX_FRAGMENT),
                entry(1, ShaderStages::VERTEX_FRAGMENT),
            ],
        });
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("rain"),
            size,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("rain"),
            layout: &group_layout,
            entries: &[
                bind(0, globals.as_entire_binding()),
                bind(1, buffer.as_entire_binding()),
            ],
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("rain"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            layout: device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("rain"),
                bind_group_layouts: &[Some(&group_layout)],
                immediate_size: 0,
            }),
            buffer,
            group,
            color: None,
            mask: None,
        }
    }

    fn pipeline(
        &self,
        device: &Device,
        entry: &str,
        samples: u32,
        targets: &[Option<ColorTargetState>],
    ) -> RenderPipeline {
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("rain_vs"),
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
                count: samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some(entry),
                targets,
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }

    fn draw(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline, count: u32) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..4, 0..count);
    }
}

impl VoxelRenderer {
    /// 这一帧下多大的雨（0..=1），以及各列能淋到哪里。0 表示不下。
    /// `height` 是镜头的高度，格；在云层上面时头顶没有雨。
    pub fn set_rain(&mut self, amount: f32, cover: &RainCover, height: f32) {
        self.rain.amount = amount.clamp(0., 1.) * rain_left(self.tier(), height);
        self.rain.fine = self.tier() == Tier::Top;
        if self.rain.count() == 0 {
            return;
        }
        let Some(parts) = &self.rain.parts else {
            // 第一次下雨，管线等 `prepare_rain` 建；这一帧先记下高度。
            self.rain.pending = Some(cover.clone());
            return;
        };
        parts.write(&self.queue, (self.rain.amount, self.rain.width()), cover);
    }

    /// 备好这一帧的管线，格式变了才重建。`wide` 表示走时域超分，还要写反应遮罩。
    pub(crate) fn prepare_rain(&mut self, device: &Device, output: Output, wide: bool) {
        if self.rain.count() == 0 {
            return;
        }
        let strength = (self.rain.amount, self.rain.width());
        let parts = self
            .rain
            .parts
            .get_or_insert_with(|| Parts::new(device, &self.globals));
        if let Some(cover) = self.rain.pending.take() {
            parts.write(&self.queue, strength, &cover);
        }
        if parts.color.as_ref().is_none_or(|(was, _)| *was != output) {
            let target = Some(ColorTargetState {
                format: output.format,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::ALL,
            });
            let made = parts.pipeline(device, "rain_fs", output.samples, &[target]);
            parts.color = Some((output, made));
        }
        if wide && parts.mask.is_none() {
            let target = |format, write_mask| {
                Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask,
                })
            };
            let targets = [
                target(MOTION, ColorWrites::empty()),
                target(REACTIVE, ColorWrites::ALL),
            ];
            parts.mask = Some(parts.pipeline(device, "rain_mask", 1, &targets));
        }
    }

    fn raining(&self) -> Option<&Parts> {
        // 镜头在水里时看不到雨。
        let on = self.rain.count() > 0 && self.effects.has(Effects::RAIN) && !self.is_sunk();
        self.rain.parts.as_ref().filter(|_| on)
    }

    /// 雨丝和水花，在半透明区块之后。
    pub(super) fn draw_rain(&self, pass: &mut RenderPass<'_>) {
        if let Some((parts, (_, pipeline))) =
            self.raining().and_then(|p| Some((p, p.color.as_ref()?)))
        {
            parts.draw(pass, pipeline, self.rain.count());
        }
    }

    /// 在运动通道里把雨标成每帧都变。
    pub(crate) fn draw_rain_mask(&self, pass: &mut RenderPass<'_>) {
        if let Some((parts, pipeline)) = self.raining().and_then(|p| Some((p, p.mask.as_ref()?))) {
            parts.draw(pass, pipeline, self.rain.count());
        }
    }
}

impl Parts {
    fn write(&self, queue: &Queue, (amount, width): (f32, f32), cover: &RainCover) {
        let mut data = Uniform {
            info: [amount, WIND[0], WIND[1], width],
            cover: [0.; (SIDE * SIDE) as usize],
            snow: *cover.snow(),
        };
        data.cover.copy_from_slice(cover.heights());
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&data));
    }
}

#[cfg(test)]
mod tests;
