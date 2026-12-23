//! 草丛的分布：哪几列落在同一丛里、离丛心多远。只看水平坐标，和世界状态无关。

use mw_coord::{coord, delta, hash_bits, Coord};

/// 疏密斑块的大小（方块）。
const PATCH: i32 = 11;
/// 每这么大一格地面（方块）至多一丛草。
const CLUMP: i32 = 3;
/// 一丛的半径（方块）。最大的不能超过 [`CLUMP`]，否则隔一格的丛会漏算。
const RADIUS: [f32; 2] = [1.1, 2.4];
/// 随机数低于第 1、2 个数的丛从第 1、2 档起画，其余到第 3 档才有。
const SHARE: [f32; 2] = [0.5, 0.85];

/// 坐标散列，只用整数运算，各平台一致。
pub(super) fn hash(x: Coord, y: Coord, z: Coord) -> u32 {
    let mut h = hash_bits(x).wrapping_mul(0x9E37_79B1)
        ^ hash_bits(y).wrapping_mul(0x85EB_CA77)
        ^ hash_bits(z).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// 取散列的 8 位，换成 0..=1。
pub(super) fn unit(h: u32, shift: u32) -> f32 {
    ((h >> shift) & 255) as f32 / 255.
}

/// 疏密：0（斑秃）到 1（最密），在 [`PATCH`] 格的格点之间平滑过渡。
fn lushness(x: Coord, z: Coord) -> f32 {
    let (gx, gz) = (x.div_euclid(coord(PATCH)), z.div_euclid(coord(PATCH)));
    let ease = |v: Coord| {
        let t = v.rem_euclid(coord(PATCH)) as f32 / PATCH as f32;
        t * t * (3. - 2. * t)
    };
    let (tx, tz) = (ease(x), ease(z));
    let node = |dx: Coord, dz: Coord| unit(hash(gx + dx, 77, gz + dz), 8);
    let row = |dz: Coord| node(0, dz) + (node(1, dz) - node(0, dz)) * tx;
    row(0) + (row(1) - row(0)) * tz
}

/// 一格地面在草丛里的位置。
pub(super) struct Spot {
    /// 丛心为 1，边缘为 0。
    pub(super) depth: f32,
    /// 整丛从哪一档起才画，1 到 3。
    pub(super) rank: u8,
    /// 离开丛心的方向，长度 0 到 1。
    pub(super) out: [f32; 2],
}

/// `(x, z)` 这一列落在哪丛草里；丛与丛之间的草坪返回 `None`。`amount` 是长草的多少，0 到 1。
///
/// 丛只由水平坐标决定，跨过台阶也是同一丛。
pub(super) fn clump_at(x: Coord, z: Coord, amount: f32) -> Option<Spot> {
    let (gx, gz) = (x.div_euclid(coord(CLUMP)), z.div_euclid(coord(CLUMP)));
    let mut best: Option<Spot> = None;
    for (dx, dz) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))) {
        let h = hash(gx + dx, 131, gz + dz);
        // 丛心相对这一列的位置：先按整数相减再转浮点，离原点多远都一样准。
        let at = [(gx + dx, x, 0), (gz + dz, z, 8)].map(|(g, here, bits)| {
            delta(g * coord(CLUMP), here) as f32 + (0.15 + 0.7 * unit(h, bits)) * CLUMP as f32
        });
        // 草密的一带丛多，斑秃的一带几乎没有。
        let lush = lushness((gx + dx) * coord(CLUMP), (gz + dz) * coord(CLUMP));
        if unit(h, 16) >= amount * (0.3 + 0.8 * lush) {
            continue;
        }
        let radius = RADIUS[0] + (RADIUS[1] - RADIUS[0]) * unit(h, 24);
        let roll = unit(hash(gz + dz, 57, gx + dx), 8);
        let rank = 1 + SHARE.iter().filter(|&&share| roll >= share).count() as u8;
        let out = at.map(|v| (0.5 - v) / radius);
        let depth = 1. - out[0].hypot(out[1]);
        if depth > best.as_ref().map_or(0., |b| b.depth) {
            best = Some(Spot { depth, rank, out });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一大片地里长草的列占多少。
    fn grown(amount: f32) -> f32 {
        let side = 256;
        let columns = (-side..side).flat_map(|x| (-side..side).map(move |z| (x, z)));
        let hits = columns.filter(|&(x, z)| clump_at(x, z, amount).is_some());
        hits.count() as f32 / (4 * side * side) as f32
    }

    #[test]
    fn lawn_shows_between_the_clumps() {
        assert_eq!(grown(0.), 0.);
        let (thin, full) = (grown(0.4), grown(0.85));
        assert!(thin < full * 0.7, "{thin} {full}");
        assert!(
            (0.4..0.65).contains(&full),
            "最密的草地也留出约四成草坪：{full}"
        );
    }

    #[test]
    fn a_clump_is_deepest_in_the_middle_and_leans_outwards() {
        for x in 0..64 {
            for z in 0..64 {
                let Some(spot) = clump_at(x, z, 0.85) else {
                    continue;
                };
                let away = spot.out[0].hypot(spot.out[1]);
                assert!(spot.depth > 0. && (spot.depth + away - 1.).abs() < 1e-5);
            }
        }
    }
}
