//! 最高档的几何贴图：不透明物体先写颜色、形状、受光和材质，再由一个全屏通道统一打光。
//! 着色器在 `shaders/top/`。全程单采样，锯齿交给时域抗锯齿。
use super::pipeline_set::Layouts;
use super::{geometry_group, VoxelRenderer};
use crate::effect::GeometryInputs;
use crate::gpu_timer::GpuTimer;
use crate::grid::VoxelGrid;
use crate::pipeline::{Output, DEPTH};
use crate::targets;
use mw_scene::voxel::daylight::Daylight;
use wgpu::*;

/// 四张贴图的格式，各四字节。
///
/// 0 显示空间的颜色，a 是面法线编号除以 255（255 表示转过角度，看像素法线）；1 折成正方形的像素法线（xy）、遮蔽（z，含缝隙）和凹凸的自阴影（a）；
/// 2 天光、方块光、发光（开方，1 是 64 倍）、透光；3 粗糙度、金属、灯的高光（开方，1 是 16 倍）、湿润（0.5 湿透，1 积水）。
pub(super) const LAYERS: [TextureFormat; 4] = [
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgb10a2Unorm,
    TextureFormat::Rgba8Unorm,
    TextureFormat::Rgba8Unorm,
];
/// 一套按绘制尺寸建的几何贴图。
pub(super) struct Geometry {
    size: [u32; 2],
    pub layers: [TextureView; LAYERS.len()],
    /// 半分辨率的雾。
    pub air: super::air::Half,
    /// 场景深度贴图换新时要跟着重建。
    depth: Texture,
    /// 各层和深度，换间接受光时用来重建绑定组。
    views: Vec<TextureView>,
    pub group: BindGroup,
}

/// 写几何贴图的管线，画区块和动态模型。`vs`、`fs` 是顶点和片元入口。
pub(super) fn solid_pipeline(
    device: &Device,
    module: &ShaderModule,
    layout: &PipelineLayout,
    (vs, fs): (&str, &str),
    buffers: &[VertexBufferLayout],
) -> RenderPipeline {
    let targets = LAYERS.map(|format| Some(format.into()));
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("voxel solid"),
        layout: Some(layout),
        vertex: VertexState {
            module,
            entry_point: Some(vs),
            buffers,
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
            entry_point: Some(fs),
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
    pub fn new(device: &Device, layouts: &Layouts, size: [u32; 2], depth: TextureView) -> Self {
        let layers = LAYERS.map(|format| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING;
            targets::texture(device, "geometry layer", size, output, usage)
                .create_view(&Default::default())
        });
        let views: Vec<_> = layers.iter().cloned().chain([depth.clone()]).collect();
        let group = geometry_group::group(device, &layouts.geometry, &views, None, None);
        Self {
            size,
            layers,
            air: layouts.air.half(device, size),
            depth: depth.texture().clone(),
            views,
            group,
        }
    }
}

impl VoxelRenderer {
    /// 让几何贴图符合绘制尺寸和深度贴图。
    pub(crate) fn fit_geometry(&mut self, device: &Device, size: [u32; 2], depth: &Texture) {
        let fits = |g: &Geometry| g.size == size && g.depth == *depth;
        if !self.geometry.as_ref().is_some_and(fits) {
            let made = Geometry::new(
                device,
                &self.layouts,
                size,
                depth.create_view(&Default::default()),
            );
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
        grid: Option<&'a VoxelGrid>,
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
            grid,
            sky_mirror: &self.shadow.as_ref()?.clouds.mirror()?.whole,
        })
    }

    /// 清空 `color` 并给所有画了东西的像素打光。深度只读。
    /// `indirect` 是附加通道备好的间接受光贴图，`grid` 是给倒影步进的体素网格。
    pub(crate) fn draw_light(
        &self,
        device: &Device,
        (indirect, grid): (Option<&TextureView>, Option<&VoxelGrid>),
        encoder: &mut CommandEncoder,
        color: &TextureView,
        depth: &TextureView,
    ) {
        let (Some(geometry), Some(pipeline), Some(shadow)) =
            (&self.geometry, &self.active().light, &self.shadow)
        else {
            return;
        };
        let fresh = (indirect.is_some() || grid.is_some()).then(|| {
            let traced = grid.map(|g| self.surfaces.traced(g));
            geometry_group::group(
                device,
                &self.layouts.geometry,
                &geometry.views,
                indirect,
                traced.as_ref(),
            )
        });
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
        pass.set_bind_group(1, fresh.as_ref().unwrap_or(&geometry.group), &[]);
        if let Some(lamps) = &shadow.lamps {
            pass.set_bind_group(2, &lamps.group, &[]);
        }
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
