//! 水面的波形：按风浪谱选出几百列波，每帧在显卡上合成四张可平铺的坡度图。
//!
//! 四张图的边长互不成整数比，又各转一个角度，叠起来看不出重复。每列波在图里都是整周期，
//! 传播速度按深水重力波加表面张力算。取图时看不清的短波不能丢：它们的坡度方差记在
//! [`Table::lost`]，着色器并进反光的粗糙度，远处的月光路由此拉成长条。
use super::starts::starts;
use crate::origin::Origin;
use std::f32::consts::TAU;
use wgpu::*;

/// 坡度图边长、张数和每张的波数。后两项与 `shaders/top/waves.wgsl` 相同。
const EDGE: u32 = 256;
pub(super) const LAYERS: usize = 4;
const PER_LAYER: usize = 64;
/// 缩小图的级数，直到一个像素。
const MIPS: u32 = EDGE.ilog2() + 1;
/// 各张图铺多少格宽。
pub(super) const SPANS: [f32; LAYERS] = [61.3, 16.7, 4.57, 1.27];
/// 各张图相对世界转过的角度。
pub(super) const TURNS: [f32; LAYERS] = [0.31, 1.17, 2.23, 3.71];
/// 一张图里的波长在这么多个周期之间。太少会看出重复，太多就不够细。
const CYCLES: [f32; 2] = [6., 22.];
/// 每张图的坡度方差（两个方向之和）。合起来约等于轻风下的海面。
const STEEPNESS: [f32; LAYERS] = [0.0020, 0.0024, 0.0028, 0.0024];
/// 风吹去的方向（弧度，从 x 轴转向 z 轴）。
const WIND: f32 = 0.5;

/// 着色器取图要的参数。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Table {
    /// 每张图：转角的余弦、正弦，边长的倒数，边长。
    frames: [[f32; 4]; LAYERS],
    /// 每一级缩小图里各张图丢掉的坡度方差，单个方向上的。
    lost: [[f32; LAYERS]; MIPS as usize],
    /// 渲染原点落在每张图的哪里，见 [`super::starts`]。
    starts: [[f32; 4]; LAYERS],
    /// 液体的贴图层，见 `water::Liquids`。
    liquids: [u32; 4],
}

/// 一列波。
#[derive(Clone, Copy, Debug)]
struct Wave {
    cycles: [f32; 2],
    steep: f32,
    phase: f32,
    /// 每秒转过的弧度。
    speed: f32,
}

/// 边长 `size` 的图里，每边 `n` 个周期的波还留下几成。
fn kept(n: f32, size: u32) -> f32 {
    let blur = 0.5 * TAU * n / size as f32;
    (-0.5 * blur * blur).exp()
}

/// 固定种子的随机数，0..1。
pub(super) struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x9E37_79B1).wrapping_add(0x7F4A_7C15);
        let h = (self.0 ^ (self.0 >> 15)).wrapping_mul(0x2C1B_3C6D);
        ((h ^ (h >> 13)) >> 8) as f32 / (1 << 24) as f32
    }
}

/// 第 `layer` 张图的波。
fn spectrum(layer: usize) -> Vec<Wave> {
    let mut dice = Dice(0x51_7E + layer as u32 * 977);
    let span = SPANS[layer];
    let mut waves: Vec<Wave> = Vec::with_capacity(PER_LAYER);
    while waves.len() < PER_LAYER {
        // 波长按对数均匀分布，每个倍频程的坡度相近。
        let place = (waves.len() as f32 + dice.roll()) / PER_LAYER as f32;
        let n = CYCLES[0] * (CYCLES[1] / CYCLES[0]).powf(place);
        // 长波大多顺风，看得出往哪边吹；短波各个方向都有。
        let spread = 0.4 + 0.45 * layer as f32;
        let bell = (dice.roll() + dice.roll() + dice.roll()) / 1.5 - 1.;
        let angle = WIND - TURNS[layer] + bell * spread * 1.7;
        let cycles = [(n * angle.cos()).round(), (n * angle.sin()).round()];
        if waves.iter().any(|w| w.cycles == cycles) {
            continue;
        }
        let k = TAU * cycles[0].hypot(cycles[1]) / span;
        waves.push(Wave {
            cycles,
            steep: 0.6 + 0.8 * dice.roll(),
            phase: TAU * dice.roll(),
            // 一格算一米。
            speed: (9.81 * k + 7.3e-5 * k * k * k).sqrt(),
        });
    }
    let sum: f32 = waves.iter().map(|w| w.steep * w.steep / 2.).sum();
    let scale = (STEEPNESS[layer] / sum).sqrt();
    waves.iter_mut().for_each(|w| w.steep *= scale);
    waves
}

fn table(waves: &[Vec<Wave>]) -> Table {
    let lost = |mip: usize, layer: usize| {
        let gone = waves[layer].iter().map(|w| {
            let left = kept(w.cycles[0].hypot(w.cycles[1]), EDGE >> mip);
            w.steep * w.steep / 2. * (1. - left * left)
        });
        gone.sum::<f32>() / 2.
    };
    Table {
        frames: std::array::from_fn(|i| [TURNS[i].cos(), TURNS[i].sin(), 1. / SPANS[i], SPANS[i]]),
        lost: std::array::from_fn(|mip| std::array::from_fn(|layer| lost(mip, layer))),
        starts: [[0.; 4]; LAYERS],
        liquids: [u32::MAX; 4],
    }
}

/// 波形图和合成它的计算通道。
pub(super) struct Waves {
    waves: Vec<Vec<Wave>>,
    list: Buffer,
    pipeline: ComputePipeline,
    /// 每级缩小图一组。
    groups: Vec<BindGroup>,
    pub view: TextureView,
    /// 水底光斑的图。
    pub net: TextureView,
    pub sampler: Sampler,
    pub table: Buffer,
}

impl Waves {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let waves: Vec<_> = (0..LAYERS).map(spectrum).collect();
        let buffer = |label, size: usize, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let list = buffer("waves", LAYERS * PER_LAYER * 16, BufferUsages::STORAGE);
        let params = buffer(
            "wave table",
            std::mem::size_of::<Table>(),
            BufferUsages::UNIFORM,
        );
        queue.write_buffer(&params, 0, bytemuck::bytes_of(&table(&waves)));
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("wave slopes"),
            size: Extent3d {
                width: EDGE,
                height: EDGE,
                depth_or_array_layers: LAYERS as u32,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("waves"),
            source: ShaderSource::Wgsl(include_str!("../shaders/top/waves.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("waves"),
            layout: None,
            module: &module,
            entry_point: Some("sum_waves"),
            compilation_options: Default::default(),
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        let groups = (0..MIPS)
            .map(|mip| {
                let view = texture.create_view(&TextureViewDescriptor {
                    dimension: Some(TextureViewDimension::D2Array),
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("waves"),
                    layout: &layout,
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: list.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::TextureView(&view),
                        },
                    ],
                })
            })
            .collect();
        Self {
            waves,
            list,
            pipeline,
            groups,
            view: texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                ..Default::default()
            }),
            net: super::caustics::texture(device, queue),
            sampler: device.create_sampler(&SamplerDescriptor {
                label: Some("waves"),
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            table: params,
        }
    }

    /// 渲染原点和液体贴图层，每帧都要写。
    pub fn aim(&self, queue: &Queue, origin: Origin, liquids: [u32; 4]) {
        let write = |at: usize, data: &[u8]| queue.write_buffer(&self.table, at as u64, data);
        write(
            std::mem::offset_of!(Table, liquids),
            bytemuck::cast_slice(&liquids),
        );
        write(
            std::mem::offset_of!(Table, starts),
            bytemuck::bytes_of(&starts(origin)),
        );
    }

    /// 算出 `seconds` 时刻的波形。相位在这里用双精度折回一圈以内，玩很久也不会发抖。
    pub fn update(&self, queue: &Queue, encoder: &mut CommandEncoder, seconds: f32) {
        let turn = f64::from(TAU);
        let data: Vec<[f32; 4]> = self
            .waves
            .iter()
            .flatten()
            .map(|w| {
                let moved = f64::from(w.speed) * f64::from(seconds);
                let phase = (f64::from(w.phase) - moved).rem_euclid(turn);
                [w.cycles[0], w.cycles[1], w.steep, phase as f32]
            })
            .collect();
        queue.write_buffer(&self.list, 0, bytemuck::cast_slice(&data));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("waves"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        for (mip, group) in self.groups.iter().enumerate() {
            let across = (EDGE >> mip).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(across, across, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wave_tiles_and_the_total_steepness_is_as_asked() {
        for (layer, &want) in STEEPNESS.iter().enumerate() {
            let waves = spectrum(layer);
            assert_eq!(waves.len(), PER_LAYER);
            assert!(waves
                .iter()
                .all(|w| w.cycles.iter().all(|c| c.fract() == 0.) && w.cycles != [0.; 2]));
            let sum: f32 = waves.iter().map(|w| w.steep * w.steep / 2.).sum();
            assert!((sum - want).abs() < want * 1e-3);
        }
    }

    #[test]
    fn coarser_levels_lose_more_until_nothing_is_left() {
        let t = table(&(0..LAYERS).map(spectrum).collect::<Vec<_>>());
        for (layer, want) in STEEPNESS.iter().enumerate() {
            let lost: Vec<f32> = t.lost.iter().map(|m| m[layer]).collect();
            assert!(lost.windows(2).all(|w| w[1] >= w[0]), "{lost:?}");
            assert!(lost[0] < want * 0.1, "最细一级几乎不丢");
            // 单个方向上是总方差的一半。
            assert!((lost[MIPS as usize - 1] - want / 2.).abs() < want * 1e-3);
        }
    }
}
