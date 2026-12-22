//! 最高档的几何贴图：不透明物体先写颜色、形状、受光和材质，再由一个全屏通道统一打光。
//! 着色器在 `shaders/top/`。全程单采样，锯齿交给时域抗锯齿。
use super::pipeline_set::Layouts;
use super::VoxelRenderer;
use crate::effect::GeometryInputs;
use crate::gpu_timer::GpuTimer;
use crate::pipeline::{Output, DEPTH};
use crate::targets;
use mw_scene::voxel::daylight::Daylight;
use wgpu::*;

/// 四张贴图的格式，各四字节。
///
/// 0 显示空间的颜色；1 折成正方形的法线（xy）和遮蔽（z）；
/// 2 天光、方块光、发光、透光；3 光滑度、金属，其余留空。
pub(super) const LAYERS: [TextureFormat; 4] = [
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgb10a2Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];
/// 打光通道里深度的绑定编号，排在各层之后。
const DEPTH_BINDING: u32 = LAYERS.len() as u32;

/// 一套按绘制尺寸建的几何贴图。
pub(super) struct Geometry {
    size: [u32; 2],
    layers: [TextureView; LAYERS.len()],
    /// 半分辨率的雾。
    pub air: super::air::Half,
    /// 场景深度贴图换新时要跟着重建。
    depth: Texture,
    pub group: BindGroup,
}

/// 打光通道第 1 组：几何贴图和深度。
pub(super) fn layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, sample_type| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type,
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let mut entries: Vec<_> = (0..DEPTH_BINDING)
        .map(|i| entry(i, TextureSampleType::Float { filterable: false }))
        .collect();
    entries.push(entry(DEPTH_BINDING, TextureSampleType::Depth));
    device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("geometry layers"),
        entries: &entries,
    })
}

/// 写几何贴图的管线，画区块和动态模型。
pub(super) fn solid_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
) -> RenderPipeline {
    let targets = LAYERS.map(|format| Some(format.into()));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel solid"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("solid_vs"),
            buffers: &[super::pipeline_set::VERTICES],
            compilation_options: Default::default(),
        },
        primitive: PrimitiveState {
            cull_mode: Some(Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(depth_state(true, CompareFunction::LessEqual)),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("solid_fs"),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

/// 全屏打光的管线。三角形画在最远处，深度测试只放过已经画了东西的像素。
pub(super) fn light_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    output: Output,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel light"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some("light_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(depth_state(false, CompareFunction::Greater)),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module,
            entry_point: Some("light_fs"),
            targets: &[Some(output.format.into())],
            compilation_options: Default::default(),
        }),
        cache: None,
        multiview_mask: None,
    })
}

fn depth_state(write: bool, compare: CompareFunction) -> DepthStencilState {
    DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: Default::default(),
        bias: Default::default(),
    }
}

impl Geometry {
    fn new(device: &Device, layouts: &Layouts, size: [u32; 2], depth: &Texture) -> Self {
        let layers = LAYERS.map(|format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING;
            targets::texture(device, "geometry layer", size, output, usage)
                .create_view(&Default::default())
        });
        let depth_view = depth.create_view(&Default::default());
        let entries: Vec<_> = layers
            .iter()
            .chain([&depth_view])
            .enumerate()
            .map(|(i, view)| BindGroupEntry {
                binding: i as u32,
                resource: BindingResource::TextureView(view),
            })
            .collect();
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("geometry layers"),
            layout: &layouts.geometry,
            entries: &entries,
        });
        Self {
            size,
            layers,
            air: layouts.air.half(device, size),
            depth: depth.clone(),
            group,
        }
    }
}

impl VoxelRenderer {
    /// 让几何贴图符合绘制尺寸和深度贴图。
    pub(crate) fn fit_geometry(&mut self, device: &Device, size: [u32; 2], depth: &Texture) {
        let fits = |g: &Geometry| g.size == size && g.depth == *depth;
        if !self.geometry.as_ref().is_some_and(fits) {
            let made = Geometry::new(device, &self.layouts, size, depth);
            self.geometry = Some(made);
        }
    }

    fn begin_solid<'e>(
        &self,
        encoder: &'e mut CommandEncoder,
        depth: &TextureView,
        clear: bool,
    ) -> Option<RenderPass<'e>> {
        let geometry = self.geometry.as_ref()?;
        let attachments = geometry.layers.each_ref().map(|view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load: if clear {
                        LoadOp::Clear(Color::TRANSPARENT)
                    } else {
                        LoadOp::Load
                    },
                    store: StoreOp::Store,
                },
            })
        });
        let load = if clear {
            LoadOp::Clear(1.)
        } else {
            LoadOp::Load
        };
        Some(encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("solid"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(Operations {
                    load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }))
    }

    /// 把不透明区块画进几何贴图。`clear` 为假时接着上一遍画；`models` 表示连动态模型一起画。
    pub(crate) fn draw_solid(
        &self,
        encoder: &mut CommandEncoder,
        depth: &TextureView,
        clear: bool,
        indirect: Option<&Buffer>,
        models: bool,
        timer: Option<&GpuTimer>,
    ) {
        let Some(mut pass) = self.begin_solid(encoder, depth, clear) else {
            return;
        };
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        self.draw_opaque(&mut pass, indirect);
        if models {
            self.draw_models(&mut pass);
        }
        if let Some(t) = timer {
            t.close(&mut pass);
        }
    }

    /// 这一刻的光。只有最高档按大气计算，其余档没有。
    pub(crate) fn daylight(&self) -> Option<&Daylight> {
        self.heavens.daylight().filter(|_| self.caps().deferred)
    }

    /// 几何贴图画完后，给附加通道看的部分。
    pub(crate) fn geometry_inputs<'a>(
        &'a self,
        frame: crate::effect::FrameInputs,
        depth: &'a TextureView,
    ) -> Option<GeometryInputs<'a>> {
        let [albedo, shape, light, material] = self.geometry.as_ref()?.layers.each_ref();
        Some(GeometryInputs {
            frame,
            depth,
            albedo,
            shape,
            light,
            material,
            daylight: self.daylight()?,
        })
    }

    /// 清空 `color` 并给所有画了东西的像素打光。深度只读。
    pub(crate) fn draw_light(
        &self,
        encoder: &mut CommandEncoder,
        color: &TextureView,
        depth: &TextureView,
    ) {
        let (Some(geometry), Some(pipeline), Some(shadow)) =
            (&self.geometry, &self.active().light, &self.shadow)
        else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("light"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &geometry.group, &[]);
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
