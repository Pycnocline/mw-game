//! 云的三维噪声：四面都能无缝平铺。两个通道，r 是大团块，g 是边缘的细节。

/// 边长，2 的幂。
pub const EDGE: u32 = 64;

/// 整数哈希，取 0..1。
fn hash(x: u32, y: u32, z: u32, salt: u32) -> f32 {
    let mut h = x.wrapping_mul(0x8da6_b343)
        ^ y.wrapping_mul(0xd816_3841)
        ^ z.wrapping_mul(0xcb1a_b31f)
        ^ salt.wrapping_mul(0x1656_67b1);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    ((h ^ (h >> 16)) >> 8) as f32 / 16_777_216.
}

/// 每条边 `cells` 格，每格一个点：离最近的点越近值越大。
struct Bubbles {
    cells: u32,
    points: Vec<[f32; 3]>,
}

impl Bubbles {
    fn new(cells: u32) -> Self {
        let points = (0..cells * cells * cells)
            .map(|i| {
                let (x, y, z) = (i % cells, i / cells % cells, i / cells / cells);
                [0, 1, 2].map(|axis| hash(x, y, z, cells * 4 + axis))
            })
            .collect();
        Self { cells, points }
    }

    fn at(&self, p: [f32; 3]) -> f32 {
        let n = self.cells as i32;
        let q = p.map(|v| v * n as f32);
        let base = q.map(|v| v.floor() as i32);
        let mut best = 1f32;
        for i in 0..27 {
            let cell = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            let c = [0, 1, 2].map(|a| base[a] + cell[a]);
            let w = c.map(|v| v.rem_euclid(n));
            let o = self.points[(w[0] + (w[1] + w[2] * n) * n) as usize];
            let d: f32 = (0..3).map(|a| (c[a] as f32 + o[a] - q[a]).powi(2)).sum();
            best = best.min(d);
        }
        1. - best.sqrt()
    }
}

/// 平滑插值的格点噪声，按 `cells` 平铺。
fn smooth(p: [f32; 3], cells: u32) -> f32 {
    let q = p.map(|v| v * cells as f32);
    let i = q.map(|v| v.floor() as u32);
    let f = [0, 1, 2].map(|a| {
        let t = q[a] - i[a] as f32;
        t * t * (3. - 2. * t)
    });
    let corner = |k: u32| {
        let at = [0, 1, 2].map(|a| (i[a] + (k >> a & 1)) % cells);
        let w: f32 = (0..3)
            .map(|a| if k >> a & 1 == 1 { f[a] } else { 1. - f[a] })
            .product();
        hash(at[0], at[1], at[2], cells) * w
    };
    (0..8).map(corner).sum()
}

/// 把一个通道拉满 0..1。
fn stretch(values: &[f32]) -> impl Iterator<Item = u8> + '_ {
    let low = values.iter().copied().fold(f32::MAX, f32::min);
    let high = values.iter().copied().fold(f32::MIN, f32::max);
    values
        .iter()
        .map(move |v| ((v - low) / (high - low) * 255.).round() as u8)
}

/// 算出整张贴图，每个纹素两个字节。
pub fn bake() -> Vec<u8> {
    let [big, mid, small] = [4, 8, 16].map(Bubbles::new);
    let count = (EDGE * EDGE * EDGE) as usize;
    let (mut body, mut fluff) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for i in 0..EDGE * EDGE * EDGE {
        let p = [i % EDGE, i / EDGE % EDGE, i / EDGE / EDGE].map(|v| v as f32 / EDGE as f32);
        let (b, m, s) = (big.at(p), mid.at(p), small.at(p));
        let soft = smooth(p, 4) * 0.6 + smooth(p, 8) * 0.4;
        body.push(b * 0.5 + m * 0.2 + soft * 0.5);
        fluff.push(m * 0.6 + s * 0.4);
    }
    stretch(&body)
        .zip(stretch(&fluff))
        .flat_map(|(a, b)| [a, b])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 跨过边界的变化不比内部相邻两格大，平铺才看不出接缝。
    #[test]
    fn the_volume_tiles_and_uses_the_whole_range() {
        let data = bake();
        let e = EDGE as usize;
        assert_eq!(data.len(), e * e * e * 2);
        for channel in 0..2 {
            let at =
                |x: usize, y: usize, z: usize| i32::from(data[((z * e + y) * e + x) * 2 + channel]);
            let step = |x: usize| {
                (0..e * e)
                    .map(|k| (at(x, k % e, k / e) - at((x + 1) % e, k % e, k / e)).abs())
                    .max()
            };
            let inside = (0..e - 1).filter_map(step).max();
            assert!(step(e - 1) <= inside, "通道 {channel} 有接缝");
            let all = || data.iter().skip(channel).step_by(2);
            assert_eq!((all().min(), all().max()), (Some(&0), Some(&255)));
        }
    }

    /// 离原点远时坐标数值很大，有的显卡直接取会丢小数位，云碎成菱形。软件渲染看不出来，只能查写法。
    #[test]
    fn shaders_wrap_coordinates_before_sampling() {
        let shared = include_str!("../shaders/clouds.wgsl");
        assert_eq!(shared.matches("(cloud_noise,").count(), 1);
        assert!(shared.contains("textureSampleLevel(cloud_noise, cloud_repeat, fract(at), 0.)"));
        for own in [
            include_str!("../shaders/top/clouds.wgsl"),
            include_str!("../shaders/top/clouds_high.wgsl"),
            include_str!("../shaders/top/air.wgsl"),
            include_str!("../shaders/top/air_clouds.wgsl"),
        ] {
            assert!(!own.contains("(cloud_noise,"), "改用 cloud_grain");
        }
    }
}
