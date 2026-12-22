//! 最高档的天空和主光：按 mw-scene 的大气模型算出这一刻的光，写进着色器读的数据块，
//! 并把天空画成一张全景贴图。只在日月方向或天气变了的时候重算。着色器在 `shaders/top/`。
use super::VoxelRenderer;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::voxel::atmosphere::{Atmosphere, CLEAR_SIZE, SPREAD_SIZE};
use mw_scene::voxel::daylight::Daylight;
use mw_scene::voxel::mist::Mist;
use mw_scene::voxel::sky::SkyState;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;

const PANORAMA: TextureFormat = TextureFormat::Rgba16Float;
const SIZE: [u32; 2] = [256, 128];
const SHADER: &str = concat!(
    include_str!("shaders/top/daylight.wgsl"),
    include_str!("shaders/top/panorama.wgsl")
);
/// 第 0 组里从这个编号开始连续三项。
const FIRST: u32 = 2;
/// 日月看上去的角半径，弧度。比真实的大几倍，方块世界的视野里才像样。
const SUN_RADIUS: f32 = 0.013;
const MOON_RADIUS: f32 = 0.018;
/// 方向变化小于它（弧度）时沿用上次的结果。
const STILL: f32 = 0.0004;

/// 布局与 `shaders/top/daylight.wgsl` 的 `Daylight` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    sun: [f32; 4],
    sun_light: [f32; 4],
    moon: [f32; 4],
    moon_light: [f32; 4],
    main_light: [f32; 4],
    cloud: [f32; 4],
    night: [f32; 4],
    mist: [f32; 4],
    weather: [f32; 4],
    haze: [f32; 4],
    blush: [f32; 4],
    sky: [[f32; 4]; 9],
}

impl Block {
    fn new(day: &Daylight, sky: &SkyState) -> Self {
        let mist = Mist::of(sky);
        let with = |v: Vec3, w: f32| v.extend(w).to_array();
        let height = day.sun.body.dir.y;
        // 日落后天色慢慢暗透，星星才出来。
        let t = ((0.02 - height) / 0.2).clamp(0., 1.);
        let dark = t * t * (3. - 2. * t);
        let led_by_sun = f32::from(day.sun.body.dir.y >= day.moon.body.dir.y);
        Self {
            sun: with(day.sun.body.dir, SUN_RADIUS),
            sun_light: with(day.sun.body.light, led_by_sun),
            moon: with(day.moon.body.dir, MOON_RADIUS),
            moon_light: with(day.moon.body.light, dark),
            main_light: with(mist.gilded(day.main.light), day.strength()),
            cloud: with(day.cloud, day.overcast),
            night: with(Daylight::night(), 0.),
            mist: [mist.even, mist.low, mist.floor, mist.depth],
            weather: [sky.storm, sky.mood.heaps, sky.mood.veils, day.rich],
            haze: [
                mist.haze,
                mist.haze_depth,
                sky.mood.dust,
                f32::from(day.by_sun),
            ],
            blush: with(day.blush, 0.),
            sky: day.sky.map(|c| with(c, 0.)),
        }
    }
}

struct Painter {
    pipeline: RenderPipeline,
    group: BindGroup,
}

pub(super) struct Heavens {
    block: Buffer,
    panorama: TextureView,
    sampler: Sampler,
    painter: Option<Painter>,
    now: Option<(SkyState, Daylight)>,
    /// 数据块换过了，全景还没重画。
    stale: bool,
}

/// 第 0 组布局里天空的部分。
pub(super) fn layout_entries() -> [BindGroupLayoutEntry; 3] {
    let entry = |binding, visibility, ty| BindGroupLayoutEntry {
        binding: FIRST + binding,
        visibility,
        ty,
        count: None,
    };
    let block = BindingType::Buffer {
        ty: BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    };
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    [
        entry(0, ShaderStages::VERTEX_FRAGMENT, block),
        entry(1, ShaderStages::FRAGMENT, texture),
        entry(2, ShaderStages::FRAGMENT, sampler),
    ]
}

/// 显示空间里的近似颜色，给还在用旧字段的雨和附加通道。
fn shown(c: Vec3) -> [f32; 3] {
    c.to_array()
        .map(|v| (1. - (-v * 1.25).exp()).max(0.).sqrt())
}

impl Heavens {
    pub fn new(device: &Device) -> Self {
        let panorama = device.create_texture(&TextureDescriptor {
            label: Some("sky panorama"),
            size: Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: PANORAMA,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self {
            block: device.create_buffer(&BufferDescriptor {
                label: Some("daylight"),
                size: std::mem::size_of::<Block>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            panorama: panorama.create_view(&Default::default()),
            sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("sky panorama"),
                // 横向是一整圈，首尾相接。
                address_mode_u: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                // 环境贴图也用它取样，要在两级之间过渡。
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            painter: None,
            now: None,
            stale: true,
        }
    }

    pub fn entries(&self) -> [BindGroupEntry<'_>; 3] {
        [
            self.block.as_entire_binding(),
            BindingResource::TextureView(&self.panorama),
            BindingResource::Sampler(&self.sampler),
        ]
        .map({
            let mut binding = FIRST;
            move |resource| {
                let entry = BindGroupEntry { binding, resource };
                binding += 1;
                entry
            }
        })
    }

    /// 算出这一刻的光。返回给其余着色器用的天空状态：太阳方向换成投影子的主光，颜色取自大气。
    pub fn update(&mut self, queue: &Queue, sky: &SkyState) -> SkyState {
        let near = |old: &SkyState| {
            let turned = Vec3::from(old.sun_dir).distance(Vec3::from(sky.sun_dir));
            turned < STILL
                && (old.overcast - sky.overcast).abs() < 0.002
                && (old.storm - sky.storm).abs() < 0.002
                && old.mood.near(&sky.mood)
        };
        if !self.now.as_ref().is_some_and(|(old, _)| near(old)) {
            let day = Daylight::of(sky);
            queue.write_buffer(&self.block, 0, bytemuck::bytes_of(&Block::new(&day, sky)));
            self.now = Some((*sky, day));
            self.stale = true;
        }
        let Some((_, day)) = &self.now else {
            return *sky;
        };
        SkyState {
            sun_dir: day.main.dir.to_array(),
            daylight: day.strength(),
            zenith: shown(day.sky_on(Vec3::Y)),
            horizon: shown(day.sky_on(Vec3::new(1., 1., 0.).normalize()) * 1.2),
            ..*sky
        }
    }

    pub fn block(&self) -> &Buffer {
        &self.block
    }

    pub fn daylight(&self) -> Option<&Daylight> {
        self.now.as_ref().map(|(_, day)| day)
    }

    fn painter(&self, device: &Device, queue: &Queue) -> Painter {
        let air = Atmosphere::shared();
        let table = |label, [w, h]: [usize; 2], data: &[Vec3]| {
            let texels: Vec<[f32; 4]> = data.iter().map(|c| c.extend(1.).to_array()).collect();
            let descriptor = TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width: w as u32,
                    height: h as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba32Float,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            };
            let bytes = bytemuck::cast_slice(&texels);
            device
                .create_texture_with_data(queue, &descriptor, TextureDataOrder::LayerMajor, bytes)
                .create_view(&Default::default())
        };
        let clear = table("air clear", CLEAR_SIZE, &air.clear);
        let spread = table("air spread", [SPREAD_SIZE; 2], &air.spread);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("sky panorama"),
            source: ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("sky panorama"),
            layout: None,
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
                entry_point: Some("fs"),
                targets: &[Some(PANORAMA.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("sky panorama"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                entry(0, self.block.as_entire_binding()),
                entry(1, BindingResource::TextureView(&clear)),
                entry(2, BindingResource::TextureView(&spread)),
            ],
        });
        Painter { pipeline, group }
    }
}

impl VoxelRenderer {
    /// 光变了就重画天空全景。须在 `prepare` 之后、用到天空颜色的通道之前。
    pub(crate) fn paint_heavens(&mut self, device: &Device, encoder: &mut CommandEncoder) {
        let heavens = &mut self.heavens;
        if !heavens.stale || heavens.now.is_none() {
            return;
        }
        if heavens.painter.is_none() {
            heavens.painter = Some(heavens.painter(device, &self.queue));
        }
        let Some(painter) = &heavens.painter else {
            return;
        };
        crate::post::fill(
            encoder,
            &painter.pipeline,
            &painter.group,
            &heavens.panorama,
            LoadOp::Clear(Color::BLACK),
        );
        heavens.stale = false;
    }
}
