//! 画进几何贴图和场景颜色的管线。
use crate::show::Spark;
use crate::volumes::{Parts, Volumes};
use layouts::{bind, layouts};
use wgpu::*;

mod layouts;

/// 几何贴图四层的格式，见渲染器的 `voxel/deferred.rs`。
const LAYERS: [TextureFormat; 4] = [
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgb10a2Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];

/// 拼好的画面着色器。
pub fn source() -> String {
    [
        include_str!("shaders/scene.wgsl"),
        include_str!("shaders/smoke.wgsl"),
        include_str!("shaders/spark.wgsl"),
        include_str!("shaders/scorch.wgsl"),
        include_str!("shaders/ground.wgsl"),
    ]
    .concat()
}

/// 画面这边的管线和布局。
pub struct Draw {
    module: ShaderModule,
    field: BindGroupLayout,
    screen: BindGroupLayout,
    /// 地面熏黑，还有引信往下烧。
    pub scorch: RenderPipeline,
    pub smoke: RenderPipeline,
    pub spark: RenderPipeline,
    /// 地面上的火光和烟影，颜色格式跟着场景走。
    ground: Option<(TextureFormat, RenderPipeline)>,
}

/// 一条管线哪里和别的不一样。
struct Kind<'a> {
    groups: &'a [Option<&'a BindGroupLayout>],
    entries: [&'a str; 2],
    targets: &'a [Option<ColorTargetState>],
    deep: bool,
    buffers: &'a [VertexBufferLayout<'a>],
}

fn pipeline(device: &Device, module: &ShaderModule, kind: &Kind<'_>) -> RenderPipeline {
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("blast"),
        bind_group_layouts: kind.groups,
        immediate_size: 0,
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(kind.entries[1]),
        layout: Some(&layout),
        vertex: VertexState {
            module,
            entry_point: Some(kind.entries[0]),
            buffers: kind.buffers,
            compilation_options: PipelineCompilationOptions::default(),
        },
        primitive: PrimitiveState::default(),
        depth_stencil: kind.deep.then(|| DepthStencilState {
            format: mw_graphics::DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::LessEqual),
            stencil: StencilState::default(),
            bias: DepthBiasState::default(),
        }),
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some(kind.entries[1]),
            targets: kind.targets,
            compilation_options: PipelineCompilationOptions::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

/// 颜色按 `源 × src + 原来 × dst` 混。
fn blended(
    format: TextureFormat,
    [src_factor, dst_factor]: [BlendFactor; 2],
    write_mask: ColorWrites,
) -> Option<ColorTargetState> {
    Some(ColorTargetState {
        format,
        blend: Some(BlendState {
            color: BlendComponent {
                src_factor,
                dst_factor,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent::REPLACE,
        }),
        write_mask,
    })
}

impl Draw {
    /// 编好除 `ground` 以外的管线。
    pub fn new(device: &Device) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("blast"),
            source: ShaderSource::Wgsl(source().into()),
        });
        let [field, screen] = layouts(device);
        let solid = LAYERS.map(|f| Some(f.into()));
        let burnt = [
            blended(
                LAYERS[0],
                [BlendFactor::Dst, BlendFactor::Zero],
                ColorWrites::COLOR,
            ),
            blended(
                LAYERS[2],
                [BlendFactor::One, BlendFactor::One],
                ColorWrites::BLUE,
            ),
        ];
        let row = vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let rows = [VertexBufferLayout {
            array_stride: size_of::<Spark>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &row,
        }];
        let (one, two) = ([Some(&field)], [Some(&field), Some(&screen)]);
        let make = |kind| pipeline(device, &module, &kind);
        let scorch = make(Kind {
            groups: &two,
            entries: ["full_vs", "scorch_fs"],
            targets: &burnt,
            deep: false,
            buffers: &[],
        });
        let smoke = make(Kind {
            groups: &one,
            entries: ["full_vs", "smoke_fs"],
            targets: &solid,
            deep: true,
            buffers: &[],
        });
        let spark = make(Kind {
            groups: &one,
            entries: ["spark_vs", "spark_fs"],
            targets: &solid,
            deep: true,
            buffers: &rows,
        });
        Self {
            scorch,
            smoke,
            spark,
            ground: None,
            module,
            field,
            screen,
        }
    }

    /// 地面受光那遍的管线。结果是原来的画面乘 a 再加 rgb。
    pub fn ground(&mut self, device: &Device, format: TextureFormat) -> &RenderPipeline {
        if self.ground.as_ref().is_none_or(|(f, _)| *f != format) {
            let kind = Kind {
                groups: &[Some(&self.field), Some(&self.screen)],
                entries: ["full_vs", "ground_fs"],
                targets: &[blended(
                    format,
                    [BlendFactor::One, BlendFactor::SrcAlpha],
                    ColorWrites::COLOR,
                )],
                deep: false,
                buffers: &[],
            };
            self.ground = None;
            let made = pipeline(device, &self.module, &kind);
            return &self.ground.insert((format, made)).1;
        }
        &self.ground.as_ref().expect("上面刚核对过").1
    }

    /// 场的绑定组。
    pub fn bind_field(
        &self,
        device: &Device,
        uniform: &Buffer,
        v: &Volumes,
        parts: &Parts,
    ) -> BindGroup {
        let t = BindingResource::TextureView;
        let all = [
            uniform.as_entire_binding(),
            t(&v.mat),
            t(&v.light),
            t(&v.coarse),
            t(&parts.noise),
            BindingResource::Sampler(&parts.repeat),
            BindingResource::Sampler(&parts.clamped),
            t(&v.wall),
            parts.lamps.as_entire_binding(),
        ];
        bind(device, &self.field, all)
    }

    /// 屏幕贴图的绑定组：深度、颜色、形状、材质。
    pub fn bind_screen(&self, device: &Device, views: [&TextureView; 4]) -> BindGroup {
        bind(
            device,
            &self.screen,
            views.map(BindingResource::TextureView),
        )
    }
}
