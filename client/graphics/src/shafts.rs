//! 高档光影的光柱：主通道之后在半分辨率步进一次阴影图，再按场景深度放大叠回画面。
//! 读场景深度和区块渲染器的阴影图，写进场景颜色；不改区块着色器。
use crate::pipeline::Output;
use crate::targets::{texture, Image};
use wgpu::*;

/// 半分辨率结果：亮度和到视点的距离。
const HALF: TextureFormat = TextureFormat::Rg16Float;
const SOURCE: &str = include_str!("shafts.wgsl");
const DEPTH_DECL: &str = "var scene_depth: texture_depth_2d;";
const DEPTH_DECL_MS: &str = "var scene_depth: texture_depth_multisampled_2d;";
const SAMPLES_DECL: &str = "const SAMPLES = 1;";

/// 光柱要的区块渲染器资源。
#[derive(Clone, Copy)]
pub(crate) struct Source<'a> {
    /// 本帧全局量，和区块着色器同一块。
    pub globals: &'a Buffer,
    /// 高档阴影图。
    pub shadow: &'a TextureView,
}

/// 随叠加目标格式和深度采样数变化的管线。
struct Pipelines {
    key: (TextureFormat, u32),
    march: RenderPipeline,
    add: RenderPipeline,
    globals: BindGroupLayout,
    march_inputs: BindGroupLayout,
    add_inputs: BindGroupLayout,
}

pub(crate) struct Shafts {
    sampler: Sampler,
    pipelines: Option<Pipelines>,
    /// 这组格式和采样数建不出管线，不再重试。
    unsupported: Option<(TextureFormat, u32)>,
    half: Option<([u32; 2], Image)>,
}

/// 场景深度与输出：叠到 `color` 上，`output` 是它的格式和深度的采样数。
pub(crate) struct Frame<'a> {
    pub depth: &'a TextureView,
    pub color: &'a TextureView,
    pub output: Output,
    /// 绘制尺寸。
    pub size: [u32; 2],
}

impl Shafts {
    pub fn new(device: &Device) -> Self {
        Self {
            sampler: device.create_sampler(&SamplerDescriptor {
                compare: Some(CompareFunction::LessEqual),
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            pipelines: None,
            unsupported: None,
            half: None,
        }
    }

    pub fn record(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        source: Source<'_>,
        frame: Frame<'_>,
    ) {
        let key = (frame.output.format, frame.output.samples);
        if self.unsupported == Some(key) {
            return;
        }
        if self.pipelines.as_ref().is_none_or(|p| p.key != key) {
            // 有的设备读不了多重采样深度；那时只是没有光柱，不能让游戏退出。
            let validation = device.push_error_scope(ErrorFilter::Validation);
            let built = build(device, key.0, key.1);
            if let Some(e) = pollster::block_on(validation.pop()) {
                eprintln!("这台设备画不了光柱，已跳过：{e}");
                self.unsupported = Some(key);
                self.pipelines = None;
                return;
            }
            self.pipelines = Some(built);
        }
        let size = frame.size.map(|v| v.div_ceil(2));
        if self.half.as_ref().is_none_or(|h| h.0 != size) {
            let single = Output {
                format: HALF,
                samples: 1,
            };
            let t = texture(
                device,
                "shafts",
                size,
                single,
                TextureUsages::TEXTURE_BINDING,
            );
            let view = t.create_view(&Default::default());
            self.half = Some((size, Image { texture: t, view }));
        }
        let (Some(p), Some((_, half))) = (&self.pipelines, &self.half) else {
            return;
        };
        let group = |layout, entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("shafts"),
                layout,
                entries,
            })
        };
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let globals = group(&p.globals, &[entry(0, source.globals.as_entire_binding())]);
        let march = group(
            &p.march_inputs,
            &[
                entry(0, BindingResource::TextureView(frame.depth)),
                entry(1, BindingResource::TextureView(source.shadow)),
                entry(2, BindingResource::Sampler(&self.sampler)),
            ],
        );
        let add = group(
            &p.add_inputs,
            &[
                entry(0, BindingResource::TextureView(frame.depth)),
                entry(3, BindingResource::TextureView(&half.view)),
            ],
        );
        let steps = [
            (&half.view, &p.march, &march, LoadOp::Clear(Color::BLACK)),
            (frame.color, &p.add, &add, LoadOp::Load),
        ];
        for (view, pipeline, inputs, load) in steps {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("shafts"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    depth_slice: None,
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load,
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &globals, &[]);
            pass.set_bind_group(1, inputs, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// 按深度采样数改写着色器源码。
pub(crate) fn source(samples: u32) -> String {
    if samples > 1 {
        SOURCE
            .replace(DEPTH_DECL, DEPTH_DECL_MS)
            .replace(SAMPLES_DECL, &format!("const SAMPLES = {samples};"))
    } else {
        SOURCE.into()
    }
}

fn build(device: &Device, format: TextureFormat, samples: u32) -> Pipelines {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("shafts"),
        source: ShaderSource::Wgsl(source(samples).into()),
    });
    let entry = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let layout = |entries: &[BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shafts"),
            entries,
        })
    };
    let sampled = |sample_type, multisampled| BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled,
    };
    let depth = entry(0, sampled(TextureSampleType::Depth, samples > 1));
    let globals = layout(&[entry(
        0,
        BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )]);
    let march_inputs = layout(&[
        depth,
        entry(1, sampled(TextureSampleType::Depth, false)),
        entry(2, BindingType::Sampler(SamplerBindingType::Comparison)),
    ]);
    let add_inputs = layout(&[
        depth,
        entry(
            3,
            sampled(TextureSampleType::Float { filterable: false }, false),
        ),
    ]);
    let make = |inputs, fs, format: TextureFormat, blend| {
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("shafts"),
            bind_group_layouts: &[Some(&globals), Some(inputs)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("shafts"),
            layout: Some(&pipeline_layout),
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
                entry_point: Some(fs),
                targets: &[Some(ColorTargetState {
                    format,
                    blend,
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    };
    // 颜色相加，透明度保持原样。
    let additive = BlendState {
        color: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };
    Pipelines {
        key: (format, samples),
        march: make(&march_inputs, "march", HALF, None),
        add: make(&add_inputs, "add", format, Some(additive)),
        globals,
        march_inputs,
        add_inputs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_multisampled_variant_replaces_exactly_the_scene_depth() {
        assert_eq!(SOURCE.matches(DEPTH_DECL).count(), 1);
        assert_eq!(SOURCE.matches(SAMPLES_DECL).count(), 1);
        let ms = source(4);
        assert!(ms.contains(DEPTH_DECL_MS) && ms.contains("const SAMPLES = 4;"));
        assert!(ms.contains("var shadow_map: texture_depth_2d;"));
    }
}
