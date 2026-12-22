//! 景深：离对焦点越远越虚。只读线性颜色和单采样深度，写一张同样大小的线性颜色。
//!
//! 对焦在画面中间，转头后慢慢对上。各通道的做法见 `blur.wgsl`。
use super::EXPOSURE;
use crate::pipeline::Output;
use crate::targets::{self, WIDE};
use crate::view::NEAR;
use wgpu::*;

/// 画面高度的几分之几：距离倒数每差 1（比如 1 格远和无穷远），虚化半径差多少。
const APERTURE: f32 = 0.02;
/// 虚化半径上限，画面高度的几分之几。
const WIDEST: f32 = 0.016;
/// 对焦快慢：每秒向新焦点靠近的速率。
const FOCUS_PER_SECOND: f32 = 5.;

/// 画得多细。降档时只改这里。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// 虚化层最多几行；窗口不到两倍高时用窗口的一半。
    pub lines: u32,
    /// 每个像素在圆盘里取多少个点。
    pub samples: u32,
}

impl Detail {
    pub const BEST: Self = Self {
        lines: 720,
        samples: 80,
    };

    /// 虚化层的尺寸。
    fn size(self, [width, height]: [u32; 2]) -> [u32; 2] {
        let lines = (height / 2).clamp(1, self.lines.max(1));
        let wide = f64::from(width) * f64::from(lines) / f64::from(height.max(1));
        [(wide.round() as u32).max(1), lines]
    }
}

/// 随窗口尺寸重建的贴图。
struct Sheets {
    size: [u32; 2],
    half: TextureView,
    behind: TextureView,
    front: TextureView,
    result: TextureView,
}

pub struct Blur {
    detail: Detail,
    layout: BindGroupLayout,
    sampler: Sampler,
    values: Buffer,
    measure: RenderPipeline,
    half: RenderPipeline,
    gather: RenderPipeline,
    lay: RenderPipeline,
    focus: TextureView,
    blank: TextureView,
    sheets: Option<Sheets>,
    focused: bool,
}

/// 一帧的输入。
pub struct Shot<'a> {
    /// 线性颜色，尺寸不限。
    pub color: &'a TextureView,
    /// 单采样深度，尺寸不限。
    pub depth: &'a TextureView,
    pub far: f32,
    /// 焦点后面和前面的东西各虚到平时的几倍，0 为始终清楚。
    pub open: [f32; 2],
    /// 结果的尺寸。
    pub size: [u32; 2],
    pub delta_ms: f32,
}

impl Blur {
    pub fn new(device: &Device, detail: Detail) -> Self {
        let module = device.create_shader_module(include_wgsl!("blur.wgsl"));
        let layout = layout(device);
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("depth blur"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str, format, count, blend| {
            let target = Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            });
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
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
                    entry_point: Some(entry),
                    targets: &vec![target; count],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            detail,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            values: device.create_buffer(&BufferDescriptor {
                label: Some("depth blur"),
                size: 48,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            measure: make("measure", EXPOSURE, 1, Some(BlendState::ALPHA_BLENDING)),
            half: make("half", WIDE, 1, None),
            gather: make("gather", WIDE, 2, None),
            lay: make("lay", WIDE, 1, None),
            focus: sheet(device, "focus", [1, 1], EXPOSURE),
            blank: sheet(device, "blank", [1, 1], WIDE),
            sheets: None,
            focused: false,
            layout,
        }
    }

    /// 下一帧直接对到新焦点。
    pub fn reset(&mut self) {
        self.focused = false;
    }

    /// 虚化 `shot`，返回结果。
    pub fn draw(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        shot: &Shot<'_>,
    ) -> TextureView {
        let [width, height] = shot.size.map(|v| v.max(1) as f32);
        let half = self.detail.size(shot.size);
        let adapt = if self.focused {
            1. - (-FOCUS_PER_SECOND * shot.delta_ms.max(0.) / 1000.).exp()
        } else {
            1.
        };
        let values = [
            NEAR,
            shot.far,
            APERTURE * shot.open[0],
            WIDEST,
            adapt,
            self.detail.samples.max(1) as f32,
            1. / half[1] as f32,
            width / height,
            APERTURE * shot.open[1],
        ];
        queue.write_buffer(&self.values, 0, bytemuck::cast_slice(&values));
        if self.sheets.as_ref().is_none_or(|s| s.size != shot.size) {
            self.sheets = Some(Sheets {
                size: shot.size,
                half: sheet(device, "blur half", half, WIDE),
                behind: sheet(device, "blur behind", half, WIDE),
                front: sheet(device, "blur front", half, WIDE),
                result: sheet(device, "blur result", shot.size, WIDE),
            });
        }
        let load = if self.focused {
            LoadOp::Load
        } else {
            LoadOp::Clear(Color::BLACK)
        };
        self.focused = true;
        let clear = LoadOp::Clear(Color::BLACK);
        let blank = &self.blank;
        let none = [blank, blank];
        let Some(s) = &self.sheets else {
            return shot.color.clone();
        };
        let mut run = |pipeline, image, focus, layers, to: &[&TextureView], load| {
            let group = self.group(device, (image, shot.depth), focus, layers);
            pass(encoder, pipeline, &group, to, load);
        };
        run(&self.measure, blank, blank, none, &[&self.focus], load);
        run(&self.half, shot.color, &self.focus, none, &[&s.half], clear);
        let layers = [&s.behind, &s.front];
        run(&self.gather, &s.half, blank, none, &layers, clear);
        let done = [&s.result];
        run(&self.lay, shot.color, &self.focus, layers, &done, clear);
        s.result.clone()
    }

    fn group(
        &self,
        device: &Device,
        (image, depth): (&TextureView, &TextureView),
        focus: &TextureView,
        [behind, front]: [&TextureView; 2],
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("depth blur"),
            layout: &self.layout,
            entries: &[
                entry(0, BindingResource::TextureView(image)),
                entry(1, BindingResource::Sampler(&self.sampler)),
                entry(2, self.values.as_entire_binding()),
                entry(3, BindingResource::TextureView(depth)),
                entry(4, BindingResource::TextureView(focus)),
                entry(5, BindingResource::TextureView(behind)),
                entry(6, BindingResource::TextureView(front)),
            ],
        })
    }
}

fn sheet(device: &Device, label: &str, size: [u32; 2], format: TextureFormat) -> TextureView {
    let output = Output { format, samples: 1 };
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    targets::texture(device, label, size, output, usage).create_view(&Default::default())
}

fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let image = |sample_type| BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let color = image(TextureSampleType::Float { filterable: true });
    let values = BindingType::Buffer {
        ty: BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("depth blur"),
        entries: &[
            entry(0, color),
            entry(1, BindingType::Sampler(SamplerBindingType::Filtering)),
            entry(2, values),
            entry(3, image(TextureSampleType::Depth)),
            entry(4, color),
            entry(5, color),
            entry(6, color),
        ],
    })
}

fn pass(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    to: &[&TextureView],
    load: LoadOp<Color>,
) {
    let targets: Vec<_> = to
        .iter()
        .map(|view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load,
                    store: StoreOp::Store,
                },
            })
        })
        .collect();
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("depth blur"),
        color_attachments: &targets,
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests;
