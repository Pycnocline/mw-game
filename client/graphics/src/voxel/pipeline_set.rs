//! 随着色器包、颜色格式和采样数变化的一组管线。整组新建、整组替换，不碰区块网格和贴图，
//! 所以换着色器包或画面设置都不必重传世界。[`Layouts`] 可以复制到工作线程，在后台编译。
use super::clear::pipelines::{self as clear_pipelines, ClearPipelines};
use super::clouds::{cloud_pipeline, PACE, SHADE, SHEET};
use super::deferred;
use super::mirror::FORMAT as MIRROR;
use super::pack::ShaderPack;
use super::parts::INSTANCES;
use super::surface_array;
use super::water::pipelines::{self as water_pipelines, WaterPipelines};
use crate::pipeline::{Output, DEPTH};
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

/// 区块顶点的字段：位置、法线与贴图坐标、贴图编号与光照。
const ATTRIBUTES: [VertexAttribute; 3] =
    vertex_attr_array![0 => Float32x3, 1 => Uint8x4, 2 => Uint8x4];

/// 区块顶点缓冲的布局。
pub(crate) const VERTICES: VertexBufferLayout<'static> = VertexBufferLayout {
    array_stride: VERTEX_BYTES as u64,
    step_mode: VertexStepMode::Vertex,
    attributes: &ATTRIBUTES,
};

/// 一套着色器包在一种输出上的全部管线。
pub(crate) struct PipelineSet {
    /// 不透明区块。最高档写几何贴图，其余直接写颜色。
    pub opaque: RenderPipeline,
    /// 按几何贴图全屏打光，最高档才有。
    pub light: Option<RenderPipeline>,
    /// 会动的部件，目标与 `opaque` 相同。着色器包没有这个入口时不画。
    pub parts: Option<RenderPipeline>,
    pub translucent: RenderPipeline,
    /// 水面，最高档才有。它和 `clear` 一起代替 `translucent`。
    pub water: Option<WaterPipelines>,
    /// 冰和玻璃，最高档才有。
    pub clear: Option<ClearPipelines>,
    pub sky: RenderPipeline,
    /// 只写深度的阴影管线，低档和高档才有。
    pub shadow: Option<RenderPipeline>,
    /// 往近处阴影图里补画会动的部件。
    pub part_shadow: Option<RenderPipeline>,
    /// 同上，画远处那张，内置高档才有。
    pub far_shadow: Option<RenderPipeline>,
    /// 往近处阴影图里补画草、花和树叶，按贴图镂空，最高档才有。
    pub plant_shadow: Option<RenderPipeline>,
    /// 玻璃的边框当实心的画，目标与 `opaque` 相同。着色器包没有这个入口时不画。
    pub frames: Option<RenderPipeline>,
    /// 边框在近处阴影图里的影子，最高档才有。
    pub frame_shadow: Option<RenderPipeline>,
    /// 阳光穿过玻璃后的颜色。
    pub stained: Option<RenderPipeline>,
    /// 画灯影，最高档才有。
    pub lamp_shadow: Option<RenderPipeline>,
    /// 画云图，内置高档才有。
    pub clouds: Option<RenderPipeline>,
    /// 画云影图，最高档才有。
    pub shade: Option<RenderPipeline>,
    /// 画环境贴图最清楚的一级，最高档才有。
    pub mirror: Option<RenderPipeline>,
    /// 雾和光柱的两步，最高档才有。
    pub air: Option<super::air::Pipelines>,
}

/// 各管线共用的绑定布局，与包和输出无关。
#[derive(Clone)]
pub(crate) struct Layouts {
    /// 第 0 组：全局量、镜头和天空。
    pub(super) globals: BindGroupLayout,
    sky: PipelineLayout,
    pub(super) base: PipelineLayout,
    /// 最高档画影子的，第 1 组多两张材质数组：要认出树叶。
    cast: PipelineLayout,
    shadowed: PipelineLayout,
    pub(super) shadow: BindGroupLayout,
    lighting: PipelineLayout,
    /// 打光通道的，比 `lighting` 多一组灯影。
    lit: PipelineLayout,
    pub(super) lamps: super::lamp_maps::Layout,
    pub(super) stained: super::stained::Layout,
    pub(super) geometry: BindGroupLayout,
    /// 写几何贴图的管线，第 1 组多两张材质数组。
    solid: PipelineLayout,
    pub(super) surfaced: BindGroupLayout,
    wet: PipelineLayout,
    pub(super) water: BindGroupLayout,
    thick: PipelineLayout,
    pub(super) clear: BindGroupLayout,
    pub(super) air: super::air::Layout,
}

impl Layouts {
    pub fn new(
        device: &Device,
        globals: &BindGroupLayout,
        tiles: &BindGroupLayout,
        origins: &BindGroupLayout,
        shadow: BindGroupLayout,
    ) -> Self {
        let layout = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let all = [Some(globals), Some(tiles), Some(origins), Some(&shadow)];
        let geometry = super::geometry_group::layout(device);
        let surfaced = surface_array::layout(device);
        let water = water_pipelines::layout(device);
        let clear = clear_pipelines::layout(device);
        let lamps = super::lamp_maps::Layout::new(device, globals, tiles, origins);
        Self {
            lit: layout(&[
                Some(globals),
                Some(&geometry),
                Some(&lamps.maps),
                Some(&shadow),
            ]),
            lamps,
            stained: super::stained::Layout::new(device, globals, &surfaced),
            lighting: layout(&[Some(globals), Some(&geometry), None, Some(&shadow)]),
            air: super::air::Layout::new(device, globals, &geometry, &shadow),
            globals: globals.clone(),
            geometry,
            cast: layout(&[Some(globals), Some(&surfaced), Some(origins)]),
            solid: layout(&[Some(globals), Some(&surfaced), Some(origins), Some(&shadow)]),
            wet: layout(&[Some(globals), Some(tiles), Some(&water), Some(&shadow)]),
            water,
            thick: layout(&[Some(globals), Some(&surfaced), Some(&clear), Some(&shadow)]),
            surfaced,
            clear,
            sky: layout(&all[..1]),
            base: layout(&all[..3]),
            shadowed: layout(&all),
            shadow,
        }
    }

    /// 编译整组管线。着色器有错时返回原因，不影响正在用的那组。
    pub fn build(
        &self,
        device: &Device,
        pack: &ShaderPack,
        output: Output,
    ) -> Result<PipelineSet, String> {
        crate::guarded(device, || {
            let caps = pack.caps();
            let source = if caps.deferred {
                clear_pipelines::source(device, &pack.source).into()
            } else {
                pack.source.as_str().into()
            };
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("voxel"),
                source: ShaderSource::Wgsl(source),
            });
            let shadowed = pack.tier.shadow_map().is_some();
            let world = if shadowed { &self.shadowed } else { &self.base };
            // 立体云的天空要读云图，它在第 3 组。
            let sky = if caps.cloud_sheet { world } else { &self.sky };
            // 最高档的天空、云和半透明方块有自己的入口，都写线性亮度。
            let (clear, heavens, clouds) = if caps.deferred {
                let clouds = ("lit_clouds_fs", &self.lighting);
                (["clear_vs", "clear_fs"], "heavens_fs", clouds)
            } else {
                (["vs", "translucent"], "sky_fs", ("clouds_fs", world))
            };
            let sheets = &[SHEET, PACE][..1 + usize::from(caps.deferred)];
            let depth_only = |entry, cut, buffers: &[VertexBufferLayout]| {
                let layout = if caps.deferred {
                    &self.cast
                } else {
                    &self.base
                };
                super::shadow::pipeline(device, &module, layout, (entry, cut), buffers)
            };
            let has = |entry: &str| pack.source.contains(&format!("fn {entry}("));
            let mesh: &[_] = &[VERTICES];
            let posed: &[_] = &[VERTICES, INSTANCES];
            let make = |label, layout, (vs, fs), buffers: &[VertexBufferLayout], blend: bool| {
                let sky = buffers.is_empty();
                device.create_render_pipeline(&RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: VertexState {
                        module: &module,
                        entry_point: Some(vs),
                        buffers,
                        compilation_options: Default::default(),
                    },
                    primitive: PrimitiveState {
                        cull_mode: (!blend && !sky).then_some(Face::Back),
                        ..Default::default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: DEPTH,
                        depth_write_enabled: Some(!blend && !sky),
                        // The sky sits at depth 1, so this keeps it behind
                        // everything already drawn.
                        depth_compare: Some(CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: MultisampleState {
                        count: output.samples,
                        ..Default::default()
                    },
                    fragment: Some(FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        targets: &[Some(ColorTargetState {
                            format: output.format,
                            blend: blend.then_some(BlendState::ALPHA_BLENDING),
                            write_mask: ColorWrites::ALL,
                        })],
                        compilation_options: Default::default(),
                    }),
                    cache: None,
                    multiview_mask: None,
                })
            };
            let layers = |entry, buffers| {
                deferred::solid_pipeline(device, &module, &self.solid, entry, buffers)
            };
            let solid = |vs, buffers| layers((vs, "solid_fs"), buffers);
            PipelineSet {
                opaque: if caps.deferred {
                    solid("solid_vs", mesh)
                } else {
                    make("voxel opaque", world, ("vs", "opaque"), mesh, false)
                },
                light: caps
                    .deferred
                    .then(|| deferred::light_pipeline(device, &module, &self.lit, output)),
                parts: if caps.deferred {
                    Some(solid("part_solid_vs", posed))
                } else {
                    has("part_vs")
                        .then(|| make("voxel parts", world, ("part_vs", "opaque"), posed, false))
                },
                translucent: make("voxel translucent", world, (clear[0], clear[1]), mesh, true),
                water: caps.deferred.then(|| {
                    water_pipelines::pipelines(device, &module, [&self.solid, &self.wet], output)
                }),
                clear: caps
                    .deferred
                    .then(|| clear_pipelines::pipelines(device, &module, &self.thick, output)),
                sky: make("voxel sky", sky, ("sky_vs", heavens), &[], false),
                clouds: caps
                    .cloud_sheet
                    .then(|| cloud_pipeline(device, &module, clouds.1, clouds.0, sheets)),
                shade: caps
                    .deferred
                    .then(|| cloud_pipeline(device, &module, world, "shade_fs", &[SHADE])),
                mirror: caps
                    .deferred
                    .then(|| cloud_pipeline(device, &module, world, "mirror_fs", &[MIRROR])),
                air: caps
                    .deferred
                    .then(|| self.air.pipelines(device, &module, &self.lighting, output)),
                shadow: shadowed.then(|| match caps.deferred {
                    true => depth_only("block_shadow_vs", Some("leafy_shadow_fs"), mesh),
                    false => depth_only("shadow_vs", None, mesh),
                }),
                part_shadow: (shadowed && has("part_shadow_vs"))
                    .then(|| depth_only("part_shadow_vs", None, posed)),
                far_shadow: caps
                    .far_shadow
                    .then(|| depth_only("far_shadow_vs", None, mesh)),
                frames: if caps.deferred {
                    Some(layers(("solid_vs", "frame_fs"), mesh))
                } else {
                    has("rims").then(|| make("voxel rims", world, ("vs", "rims"), mesh, false))
                },
                frame_shadow: caps
                    .deferred
                    .then(|| depth_only("frame_shadow_vs", Some("frame_shadow_fs"), mesh)),
                stained: caps
                    .deferred
                    .then(|| super::stained::pipeline(device, &module, &self.stained.pipeline)),
                lamp_shadow: caps.deferred.then(|| {
                    let layout = &self.lamps.cast;
                    let entry = ("lamp_shadow_vs", Some("lamp_shadow_fs"));
                    super::shadow::pipeline(device, &module, layout, entry, mesh)
                }),
                plant_shadow: caps
                    .deferred
                    .then(|| depth_only("plant_shadow_vs", Some("leafy_shadow_fs"), mesh)),
            }
        })
    }
}
