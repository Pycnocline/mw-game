//! 材质图：把资源包的 `<贴图名>_m.png` 变成着色器直接能用的两层数据。
//!
//! 一层是材质（粗糙度、金属、发光、高度），一层是细节（法线、透光、缝隙遮蔽）。法线和
//! 缝隙遮蔽都从高度算，一个画上去的像素一个值，保住像素块面。远处的层级（mip）平均的是
//! 法线本身，平均后变短的部分折成更大的粗糙度，凹凸缩小后高光变宽而不是变闪。

use mw_scene::voxel::glow::{Glow, Inside, Soaks};

/// 高度图从 0 到 255 对应的深度（格）。
pub const DEPTH: f32 = 0.14;
/// 发光倍数的上限，与资源包格式一致。
const MAX_EMISSION: f32 = 64.;
/// 没有材质图时的光滑度。
const PLAIN_SMOOTHNESS: f32 = 0.1;

/// 一个贴图槽位的材质。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Surface {
    /// 与颜色图同尺寸的材质图，原样的四个通道；没有时为空。
    pub map: Vec<u8>,
    /// 画上去的一个像素占这张图几个像素（小贴图放大后大于 1）。
    pub texel: u32,
    /// 这张图横跨几格，叶簇是 2。
    pub blocks: u32,
    /// 透光比例，255 为全透。
    pub translucency: u8,
    /// 发光倍数，见 [`pack_emission`]。
    pub emission: u8,
    /// 雨水渗下去的方式。
    pub soaks: Soaks,
    /// 半透明方块里面的介质。
    pub inside: Option<Inside>,
    /// 介质的编号，建材质数组时给，见 `clear/media.rs`；0 是没有。
    pub medium: u8,
}

impl Surface {
    pub fn new(map: Option<Vec<u8>>, texel: u32, blocks: u32, glow: Glow) -> Self {
        let map = map.unwrap_or_default();
        let glows = map.chunks_exact(4).any(|p| p[2] > 0);
        Self {
            // 没有材质图时这几项不起作用，统一成一个值，免得相同的图被分成两层。
            texel: if map.is_empty() { 0 } else { texel.max(1) },
            blocks: if map.is_empty() { 0 } else { blocks.max(1) },
            // 发光倍数只乘在发光的像素上。
            emission: if glows {
                pack_emission(glow.emission)
            } else {
                0
            },
            translucency: (glow.translucency.clamp(0., 1.) * 255.).round() as u8,
            soaks: glow.soaks,
            inside: glow.inside,
            medium: 0,
            map,
        }
    }
}

/// 发光倍数最大 64，屏幕只有 0.35：开方后存，暗的也有足够精度。着色器里平方再乘 64。
pub fn pack_emission(strength: f32) -> u8 {
    ((strength.clamp(0., MAX_EMISSION) / MAX_EMISSION).sqrt() * 255.).round() as u8
}

/// 一个像素的材质，全部是线性量，可以直接求平均。
#[derive(Clone, Copy, Default)]
struct Texel {
    /// 朝外为 z；平均后短于 1。
    normal: [f32; 3],
    /// 微表面粗糙度 α 的平方。
    alpha2: f32,
    metal: f32,
    /// 亮度，0..1 对应 0..64 倍。
    emission: f32,
    height: f32,
    cavity: f32,
    /// 颜色图在这里有多不透明，平均时当权重。
    weight: f32,
}

/// 同一层号的两张图的各级像素，从大到小。
pub struct SurfaceMips {
    pub material: Vec<Vec<u8>>,
    pub detail: Vec<Vec<u8>>,
}

/// `cover` 是同一槽位颜色图的透明度，一个像素一个字节；没有材质图时不看。
pub fn mips(surface: &Surface, cover: &[u8], size: u32) -> SurfaceMips {
    let thin = thin_and_level(surface);
    if surface.map.is_empty() {
        let kind = if surface.medium == 0 {
            kind(surface.soaks)
        } else {
            0.
        };
        return plain(thin, kind, size);
    }
    let mut texels = texels(surface, cover, size);
    if surface.medium == 0 && surface.soaks != Soaks::No {
        // 渗水的面都不是金属，这一格改记它是哪一种。
        texels
            .iter_mut()
            .for_each(|t| t.metal = kind(surface.soaks));
    }
    let mut out = SurfaceMips {
        material: Vec::new(),
        detail: Vec::new(),
    };
    let mut side = size;
    loop {
        out.material
            .push(texels.iter().flat_map(material).collect());
        out.detail
            .push(texels.iter().flat_map(|t| detail(t, thin)).collect());
        if side == 1 {
            return out;
        }
        texels = halve(&texels, side);
        side /= 2;
    }
}

/// 没有材质图的层每级都是同一个值，直接填满。
fn plain(thin: u8, metal: f32, size: u32) -> SurfaceMips {
    let flat = Texel {
        normal: [0., 0., 1.],
        metal,
        alpha2: (1. - PLAIN_SMOOTHNESS).powi(4),
        cavity: 1.,
        ..Texel::default()
    };
    let [rough, metal, glow, _] = material(&flat);
    let fill = |pixel: [u8; 4]| {
        (0..=size.ilog2())
            .map(|level| pixel.repeat((size >> level).pow(2) as usize))
            .collect()
    };
    SurfaceMips {
        material: fill([rough, metal, glow, 0]),
        detail: fill(detail(&flat, thin)),
    }
}

fn texels(s: &Surface, cover: &[u8], size: u32) -> Vec<Texel> {
    let n = size as i32;
    let index = |x: i32, y: i32| (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize * 4;
    let step = s.texel as i32;
    // 贴图里一个画上去的像素在世界里的边长（格）。
    let width = s.texel as f32 * s.blocks as f32 / size as f32;
    let strength = f32::from(s.emission) / 255.;
    (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let here = index(x, y);
            let own = f32::from(s.map[here + 3]) / 255. * DEPTH;
            // 透明的邻居没有高度，当作和自己一样高。
            let height = |dx: i32, dy: i32| {
                let k = index(x + dx * step, y + dy * step);
                if cover[k / 4] < 128 {
                    own
                } else {
                    f32::from(s.map[k + 3]) / 255. * DEPTH
                }
            };
            let slope = |a: f32, b: f32| (a - b) / (2. * width);
            let normal = unit([
                slope(height(-1, 0), height(1, 0)),
                slope(height(0, -1), height(0, 1)),
                1.,
            ]);
            // 周围八个像素各挡住多少天空：仰角正弦的平方。
            let blocked: f32 = (0..9)
                .filter(|&k| k != 4)
                .map(|k| {
                    let (dx, dy) = (k % 3 - 1, k / 3 - 1);
                    let up = (height(dx, dy) - own).max(0.);
                    let away = width * ((dx * dx + dy * dy) as f32).sqrt();
                    up * up / (up * up + away * away)
                })
                .sum();
            let rough = 1. - f32::from(s.map[here]) / 255.;
            let glow = f32::from(s.map[here + 2]) / 255. * strength * strength;
            Texel {
                normal,
                alpha2: rough.powi(4),
                metal: f32::from(s.map[here + 1]) / 255.,
                emission: glow,
                height: f32::from(s.map[here + 3]) / 255.,
                cavity: 1. - blocked / 8.,
                weight: f32::from(cover[here / 4]) / 255.,
            }
        })
        .collect()
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let len = length(v).max(1e-6);
    v.map(|c| c / len)
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

/// 每 2×2 个像素并成一个，透明的不算；全透明时照样平均，免得除以零。
fn halve(src: &[Texel], size: u32) -> Vec<Texel> {
    let half = size / 2;
    (0..half * half)
        .map(|i| {
            let (x, y) = (i % half * 2, i / half * 2);
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dy)| src[((y + dy) * size + x + dx) as usize]);
            let total: f32 = four.iter().map(|t| t.weight).sum();
            let share = |t: &Texel| {
                if total > 0. {
                    t.weight / total
                } else {
                    0.25
                }
            };
            let mean = |get: &dyn Fn(&Texel) -> f32| four.iter().map(|t| get(t) * share(t)).sum();
            Texel {
                normal: [0, 1, 2].map(|k| mean(&|t| t.normal[k])),
                alpha2: mean(&|t| t.alpha2),
                metal: mean(&|t| t.metal),
                emission: mean(&|t| t.emission),
                height: mean(&|t| t.height),
                cavity: mean(&|t| t.cavity),
                weight: total / 4.,
            }
        })
        .collect()
}

/// 渗水的面在金属那一格里记的值，solid.wgsl 按它分辨。
fn kind(soaks: Soaks) -> f32 {
    match soaks {
        Soaks::No | Soaks::Sand => 0.,
        Soaks::Cloth => 0.5,
        Soaks::Turf => 1.,
    }
}

fn byte(v: f32) -> u8 {
    (v.clamp(0., 1.) * 255.).round() as u8
}

/// 粗糙度、金属、发光（开方）、高度。高度 0 留给“没有材质图”。
fn material(t: &Texel) -> [u8; 4] {
    // 平均法线越短，说明底下的朝向越散，折成粗糙度。
    let len = length(t.normal).clamp(0.05, 1.);
    let alpha2 = (t.alpha2 + 2. * (1. - len) / len).min(1.);
    [
        byte(alpha2.powf(0.25)),
        byte(t.metal),
        byte(t.emission.sqrt()),
        byte(t.height).max(1),
    ]
}

/// 透光留高 4 位，有介质的半透明方块改记介质编号，并把第 3 位置上；第 3 位平时记渗不渗水，低 3 位记画上去的一个像素在第几级正好是一个像素，
/// 不散光的介质（玻璃）固定记 7。
fn thin_and_level(surface: &Surface) -> u8 {
    let thin = (u32::from(surface.translucency) * 15 + 127) / 255;
    let thin = if surface.medium > 0 {
        u32::from(surface.medium)
    } else {
        thin
    };
    let level = surface.texel.max(1).trailing_zeros().min(6);
    let glass = surface.medium > 0 && surface.inside.is_some_and(|i| i.cloudy == 0);
    let level = if glass { 7 } else { level };
    let soaks = surface.soaks != Soaks::No || surface.medium > 0;
    (thin << 4 | u32::from(soaks) << 3 | level) as u8
}

/// 法线的 x、y（128 为零），透光与像素级别，缝隙遮蔽。
fn detail(t: &Texel, thin: u8) -> [u8; 4] {
    let n = unit(t.normal);
    let signed = |v: f32| (v * 127. + 128.).round() as u8;
    [signed(n[0]), signed(n[1]), thin, byte(t.cavity)]
}
