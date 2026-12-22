//! 水底光斑的图：一张可平铺的亮线网，启动时算一次，和水面的波形无关。
//! 着色器拿两份错开、互相拉扯着用，看着就在动，见 `shaders/top/water_caustic.wgsl`。
use super::waves::Dice;
use std::f32::consts::TAU;
use wgpu::util::{DeviceExt, TextureDataOrder};
use wgpu::*;

const EDGE: u32 = 256;
const MIPS: u32 = EDGE.ilog2() + 1;
/// 每边几个网眼。
const CELLS: i32 = 7;
/// 存 1 的地方有平均亮度的几倍，与着色器里的 `NET_TOP` 一致。
const TOP: f32 = 6.;

/// 网眼的中心，每格一个，坐标以格为单位。
fn centres() -> Vec<[f32; 2]> {
    let mut dice = Dice(0x2F_C1);
    let mut one = || 0.12 + 0.76 * dice.roll();
    (0..CELLS * CELLS).map(|_| [one(), one()]).collect()
}

/// 离最近两个中心的距离之差：越小越靠近两个网眼的分界。
fn border(centres: &[[f32; 2]], p: [f32; 2]) -> f32 {
    let cell = p.map(|v| v.floor() as i32);
    let mut best = [f32::MAX; 2];
    for dy in -2..=2 {
        for dx in -2..=2 {
            let c = [cell[0] + dx, cell[1] + dy];
            let [x, y] = c.map(|v| v.rem_euclid(CELLS));
            let at = centres[(y * CELLS + x) as usize];
            let d = (c[0] as f32 + at[0] - p[0]).hypot(c[1] as f32 + at[1] - p[1]);
            if d < best[0] {
                best = [d, best[0]];
            } else if d < best[1] {
                best[1] = d;
            }
        }
    }
    best[1] - best[0]
}

/// 整张图，平均值为 1。
fn net() -> Vec<f32> {
    let centres = centres();
    let mut out: Vec<f32> = (0..EDGE * EDGE)
        .map(|i| {
            let [u, v] = [i % EDGE, i / EDGE].map(|k| (k as f32 + 0.5) / EDGE as f32);
            // 先把平面揉弯，直的分界才变成水波那样的弧线；都是整周期，仍能平铺。
            let bend = |a: f32, b: f32, s: f32| {
                0.20 * (TAU * (2. * a + b) + s).sin() + 0.13 * (TAU * (3. * b - 2. * a) - s).sin()
            };
            let p = [
                u * CELLS as f32 + bend(v, u, 0.7),
                v * CELLS as f32 + bend(u, v, 2.9),
            ];
            let d = border(&centres, p);
            // 细亮的芯，外面一圈淡淡的晕。
            0.22 + 2.6 * (-(d / 0.055).powi(2)).exp() + 0.9 * (-d / 0.16).exp()
        })
        .collect();
    let mean = out.iter().sum::<f32>() / out.len() as f32;
    out.iter_mut().for_each(|v| *v /= mean);
    out
}

/// 连同各级缩小图，每级都由上一级平均得来，平均亮度不变。
fn bytes() -> Vec<u8> {
    let mut level = net();
    let mut out = Vec::new();
    for mip in 0..MIPS {
        out.extend(level.iter().map(|v| (v / TOP * 255. + 0.5) as u8));
        let edge = (EDGE >> mip) as usize;
        let half = edge / 2;
        let at = |x: usize, y: usize| level[y * edge + x];
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.
            })
            .collect();
    }
    out
}

pub(super) fn texture(device: &Device, queue: &Queue) -> TextureView {
    let label = TextureDescriptor {
        label: Some("caustic net"),
        size: Extent3d {
            width: EDGE,
            height: EDGE,
            depth_or_array_layers: 1,
        },
        mip_level_count: MIPS,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::R8Unorm,
        usage: TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    device
        .create_texture_with_data(queue, &label, TextureDataOrder::LayerMajor, &bytes())
        .create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_net_tiles_keeps_its_brightness_and_fits_the_range() {
        let net = net();
        let edge = EDGE as usize;
        assert!(net.iter().all(|v| (0. ..=TOP).contains(v)));
        // 两边接得上：跨过接缝的变化不比图里别处大。
        let step = |a: usize, b: usize| (net[a] - net[b]).abs();
        let seam = (0..edge).map(|y| step(y * edge, y * edge + edge - 1));
        let inside = (0..edge).map(|y| step(y * edge + 90, y * edge + 91));
        let sum = |i: &mut dyn Iterator<Item = f32>| i.sum::<f32>();
        assert!(sum(&mut seam.into_iter()) < 2. * sum(&mut inside.into_iter()));
        // 最小一级只剩平均亮度。
        let last = f32::from(*bytes().last().unwrap()) / 255. * TOP;
        assert!((last - 1.).abs() < 0.03, "{last}");
    }
}
