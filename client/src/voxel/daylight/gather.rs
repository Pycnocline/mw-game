//! 把天空各个方向的光收成几个系数，着色器查一次就知道朝某个方向的面有多亮。

use super::{EYE_HEIGHT, GAPS, NIGHT};
use crate::voxel::atmosphere::{sphere, Atmosphere, Body, GROUND, SOIL};
use crate::voxel::tint::{luma, overcast_tint};
use glam::Vec3;

pub(super) fn basis(n: Vec3) -> [f32; 9] {
    [
        1.,
        n.y,
        n.z,
        n.x,
        n.x * n.y,
        n.y * n.z,
        3. * n.z * n.z - 1.,
        n.x * n.z,
        n.x * n.x - n.y * n.y,
    ]
}

/// 把整个天空（下半边是反光的地面）收成九个系数，并折算成朝各方向的白面看到的亮度。
/// `clouds` 是晴天的云有多亮、占天空几成。
pub(super) fn gather(
    air: &Atmosphere,
    bodies: &[Body],
    main: Body,
    overcast: f32,
    storm: f32,
    clouds: (Vec3, f32),
) -> [Vec3; 9] {
    const RAYS: usize = 128;
    let upper: Vec<(Vec3, Vec3)> = sphere(RAYS)
        .filter(|d| d.y > 0.)
        .map(|d| {
            let bare = air.sky(EYE_HEIGHT, d, bodies, 12) + NIGHT;
            (d, bare.lerp(bare.max(clouds.0), clouds.1))
        })
        .collect();
    let level = |list: &[(Vec3, Vec3)]| {
        list.iter().map(|(d, c)| *c * d.y).sum::<Vec3>() * (4. / RAYS as f32)
    };
    // 阴天时云把日月和天空的光搅匀，透下来一部分，四面八方一样灰。
    let direct: Vec3 = bodies
        .iter()
        .map(|b| b.light * air.through(GROUND, b.dir.y) * b.dir.y.max(0.))
        .sum();
    let whole = direct + level(&upper);
    let grey = Vec3::splat(luma(whole)).lerp(whole, 0.2)
        * overcast_tint(main.dir.y)
        * (0.24 - 0.12 * storm);
    let below = SOIL
        * (main.light * (1. - (1. - GAPS) * overcast) * main.dir.y
            + level(&upper).lerp(grey, overcast));
    // 各阶的归一系数，已乘上白面按余弦收光的折减（1、2/3、1/4）。
    const Y: [f32; 9] = [
        0.282_095, 0.488_603, 0.488_603, 0.488_603, 1.092_548, 1.092_548, 0.315_392, 1.092_548,
        0.546_274,
    ];
    let fold = |k: usize| match k {
        0 => 1.,
        1..=3 => 2. / 3.,
        _ => 0.25,
    };
    let mut sums = [Vec3::ZERO; 9];
    let mut add = |d: Vec3, c: Vec3| {
        for (k, b) in basis(d).into_iter().enumerate() {
            sums[k] += c * b * Y[k] * Y[k] * fold(k) * (4. * std::f32::consts::PI / RAYS as f32);
        }
    };
    for (d, c) in upper {
        // 云底比四周天边略亮。
        add(d, c.lerp(grey * (0.75 + 0.5 * d.y), overcast));
        add(-d, below);
    }
    sums
}
