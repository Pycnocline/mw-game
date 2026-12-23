//! 窗口分辨率上的后处理：泛光、自动曝光和色调映射，把线性亮度的场景写到窗口。
//!
//! 只依赖一张线性颜色的输入贴图，不关心它来自哪一档光影、有没有经过超分。
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use wgpu::*;

pub(crate) mod blur;
mod parts;
pub(crate) use parts::fill;
use parts::layout;

/// 曝光贴图的格式，1×1。
pub const EXPOSURE: TextureFormat = TextureFormat::R16Float;
/// 光晕叠加几级。
const LEVELS: usize = 5;
/// 光晕最细一级的高度，像素。各种窗口都从这一级叠起，光晕占画面的比例才一样宽。
const GLOW_HEIGHT: u32 = 270;
/// 贴图边长上限，只有极扁的窗口才碰得到。
const WIDEST: u32 = 4096;
/// 适应快慢：每秒向新曝光靠近的速率。
const ADAPT_PER_SECOND: f32 = 1.6;

/// 后处理的选择。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 光晕强度，0 关闭。
    pub bloom: f32,
    /// 自动曝光；关闭时曝光恒为 1。
    pub metering: bool,
    /// 最高档的写法：带趾部和高光滚降的曲线、更宽的曝光范围、不设门槛的光晕。
    pub film: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            bloom: 0.5,
            metering: true,
            film: false,
        }
    }
}

/// 随窗口尺寸重建的光晕贴图，尺寸见 [`level_sizes`]。
struct Glow {
    size: [u32; 2],
    views: Vec<TextureView>,
    /// 前几级只负责把大窗口平稳缩小，不参与叠加。
    lead: usize,
}

pub struct Post {
    layout: BindGroupLayout,
    sampler: Sampler,
    look: Buffer,
    first: RenderPipeline,
    down: RenderPipeline,
    up: RenderPipeline,
    meter: RenderPipeline,
    finish: RenderPipeline,
    exposure: Texture,
    exposure_view: TextureView,
    /// 绑定布局要求每个槽都有贴图，用不到的槽放它。
    blank: TextureView,
    glow: Option<Glow>,
    adapted: bool,
    /// 景深，打开时才建。
    pub(crate) blur: Option<blur::Blur>,
}

impl Post {
    pub fn new(device: &Device, queue: &Queue, window: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("post.wgsl"));
        let layout = layout(device);
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str, format, blend| {
            let constants = [("to_linear", f64::from(u8::from(window.is_srgb())))];
            let options = || PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            };
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipelines),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: options(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: options(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        let add = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        let sum = BlendState {
            color: add,
            alpha: add,
        };
        let one = |label, format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
            targets::texture(device, label, [1, 1], output, targets::readable(usage))
        };
        let exposure = one("exposure", EXPOSURE);
        // 第一帧还没测过光，超分先读到 1（半精度）。
        queue.write_texture(
            exposure.as_image_copy(),
            &0x3c00u16.to_le_bytes(),
            TexelCopyBufferLayout::default(),
            exposure.size(),
        );
        Self {
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            look: device.create_buffer(&BufferDescriptor {
                label: Some("look"),
                size: 16,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            first: make("first", WIDE, None),
            down: make("down", WIDE, None),
            up: make("up", WIDE, Some(sum)),
            meter: make("meter", EXPOSURE, Some(BlendState::ALPHA_BLENDING)),
            finish: make("finish", window, None),
            exposure_view: exposure.create_view(&Default::default()),
            exposure,
            blank: one("blank", WIDE).create_view(&Default::default()),
            glow: None,
            adapted: false,
            blur: None,
            layout,
        }
    }

    /// 1×1 的曝光值。超分读上一帧的就够。
    pub fn exposure(&self) -> &Texture {
        &self.exposure
    }

    /// 下一帧直接跳到新曝光，不慢慢适应。换世界、传送之后用。
    pub fn reset(&mut self) {
        self.adapted = false;
        if let Some(b) = &mut self.blur {
            b.reset();
        }
    }

    /// 处理线性颜色的 `from`，写到窗口贴图 `to`。`size` 是 `to` 的尺寸。
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        (from, to): (&TextureView, &TextureView),
        size: [u32; 2],
        look: Look,
        delta_ms: f32,
    ) {
        self.fit(device, size);
        let adapt = if self.adapted {
            1. - (-ADAPT_PER_SECOND * delta_ms.max(0.) / 1000.).exp()
        } else {
            1.
        };
        let flag = |on: bool| f32::from(u8::from(on));
        let values = [
            look.bloom.max(0.),
            adapt,
            flag(look.metering),
            flag(look.film),
        ];
        queue.write_buffer(&self.look, 0, bytemuck::cast_slice(&values));
        let Some(glow) = &self.glow else { return };
        let views = &glow.views;
        let clear = LoadOp::Clear(Color::BLACK);
        let blank = &self.blank;
        let mut run = |pipeline, image, extra: (&TextureView, &TextureView), to, load| {
            let group = self.group(device, image, extra.0, extra.1);
            fill(encoder, pipeline, &group, to, load);
        };
        run(&self.first, from, (blank, blank), &views[0], clear);
        for k in 1..views.len() {
            run(&self.down, &views[k - 1], (blank, blank), &views[k], clear);
        }
        let load = if self.adapted { LoadOp::Load } else { clear };
        let last = &views[views.len() - 1];
        run(&self.meter, last, (blank, blank), &self.exposure_view, load);
        if look.bloom > 0. {
            for k in (glow.lead + 1..views.len()).rev() {
                run(
                    &self.up,
                    &views[k],
                    (blank, blank),
                    &views[k - 1],
                    LoadOp::Load,
                );
            }
        }
        run(
            &self.finish,
            from,
            (&views[glow.lead], &self.exposure_view),
            to,
            clear,
        );
        self.adapted = true;
    }

    fn fit(&mut self, device: &Device, size: [u32; 2]) {
        if self.glow.as_ref().is_some_and(|g| g.size == size) {
            return;
        }
        let output = Output {
            format: WIDE,
            samples: 1,
        };
        let sizes = level_sizes(size);
        let lead = sizes.len() - LEVELS;
        let views = sizes
            .into_iter()
            .map(|s| {
                targets::texture(device, "glow", s, output, TextureUsages::TEXTURE_BINDING)
                    .create_view(&Default::default())
            })
            .collect();
        self.glow = Some(Glow { size, views, lead });
    }

    fn group(
        &self,
        device: &Device,
        image: &TextureView,
        glow: &TextureView,
        exposure: &TextureView,
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("post"),
            layout: &self.layout,
            entries: &[
                entry(0, BindingResource::TextureView(image)),
                entry(1, BindingResource::Sampler(&self.sampler)),
                entry(2, self.look.as_entire_binding()),
                entry(3, BindingResource::TextureView(glow)),
                entry(4, BindingResource::TextureView(exposure)),
            ],
        })
    }
}

/// 各级光晕的尺寸，从大到小逐级减半，最后 [`LEVELS`] 级只由窗口的宽高比决定。
/// 窗口更高时前面多垫几级：一步最多缩到四分之一，细小的亮点才不会漏采而闪烁。
fn level_sizes([width, height]: [u32; 2]) -> Vec<[u32; 2]> {
    let wide = GLOW_HEIGHT as f32 * width as f32 / height.max(1) as f32;
    let base = [(wide.round() as u32).clamp(1, WIDEST), GLOW_HEIGHT];
    let mut lead = 0;
    while (GLOW_HEIGHT << lead) * 4 < height {
        lead += 1;
    }
    let before = (1..=lead)
        .rev()
        .map(|k| base.map(|v| (v << k).min(2 * WIDEST)));
    let after = (0..LEVELS).map(|k| base.map(|v| (v >> k).max(1)));
    before.chain(after).collect()
}

#[cfg(test)]
mod tests;
