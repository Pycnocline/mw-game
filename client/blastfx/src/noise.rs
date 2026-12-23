//! 首尾相接的噪声，三种粗细叠在一起，烟按它啃出团块。

/// 边长。
pub const SIDE: usize = 32;

fn hash(p: [usize; 3], seed: u32) -> f32 {
    let mut h = (p[0] as u32).wrapping_mul(0x8da6_b343)
        ^ (p[1] as u32).wrapping_mul(0xd816_3841)
        ^ (p[2] as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.
}

fn value(p: [f32; 3], n: usize, seed: u32) -> f32 {
    let q = p.map(|v| v * n as f32);
    let c = q.map(|v| v.floor() as usize);
    let f: [f32; 3] = std::array::from_fn(|i| {
        let t = q[i] - c[i] as f32;
        t * t * (3. - 2. * t)
    });
    (0..8usize)
        .map(|k| {
            let b = [k & 1, k >> 1 & 1, k >> 2];
            let near = |i: usize| if b[i] == 1 { f[i] } else { 1. - f[i] };
            let corner = std::array::from_fn(|i| (c[i] + b[i]) % n);
            near(0) * near(1) * near(2) * hash(corner, seed)
        })
        .sum()
}

/// 每格一字节，x 最快。
pub fn bytes() -> Vec<u8> {
    let mut out = Vec::with_capacity(SIDE.pow(3));
    for i in 0..SIDE.pow(3) {
        let p = [i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE].map(|v| v as f32 / SIDE as f32);
        let puff = |n, seed| 1. - (2. * value(p, n, seed) - 1.).abs();
        let v = 0.55 * puff(4, 1) + 0.3 * puff(8, 2) + 0.15 * value(p, 16, 3);
        out.push((v * 255.) as u8);
    }
    out
}
