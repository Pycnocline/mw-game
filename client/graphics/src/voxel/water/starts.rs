//! 渲染原点（见 [`crate::origin`]）落在各张重复图案的哪里，换原点时波纹和光斑不跳。
use super::waves::{LAYERS, SPANS, TURNS};
use crate::origin::Origin;

/// 水底光斑的网铺多宽、转过角度的余弦和正弦，与 `shaders/top/water_caustic.wgsl` 相同。
/// 最后一份给水中光柱用。
const NETS: [[f32; 3]; 3] = [[5.3, 1., 0.], [7.9, 0.809, 0.588], [7.9, 1., 0.]];

/// 渲染原点落在各张波形图（xy）和光斑网（zw）的哪里，以一张图为 1。着色器从原点量起再加上它，
/// 图案就钉在世界里，换原点时不跳。用双精度算；角度和边长取着色器实际用的单精度值。
pub(super) fn starts(origin: Origin) -> [[f32; 4]; LAYERS] {
    let [x, z] = origin.blocks().map(|v| v as f64);
    let place = |[c, s, per]: [f64; 3]| {
        [(c * x + s * z) * per, (c * z - s * x) * per].map(|v| v.rem_euclid(1.) as f32)
    };
    std::array::from_fn(|i| {
        let wave = [TURNS[i].cos(), TURNS[i].sin(), 1. / SPANS[i]].map(f64::from);
        // 光斑的网转向相反。
        let net = NETS.get(i).map_or([0.; 2], |n| {
            let [wide, c, s] = n.map(f64::from);
            place([c, -s, 1. / wide])
        });
        let [a, b] = place(wave);
        [a, b, net[0], net[1]]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同一处水面，从两个原点量起，落在每张图的同一个地方。
    #[test]
    fn patterns_stay_put_when_the_origin_moves() {
        let near = Origin::default();
        let far = near.follow(glam::DVec3::new(9000., 0., -70_000.)).unwrap();
        let ([x, z], world) = (far.blocks(), [8200i64, -69_000]);
        let local = [world[0] - x, world[1] - z].map(|v| v as f32);
        let world = world.map(|v| v as f32);
        let differ = |a: f32, b: f32| ((a - b + 0.5).rem_euclid(1.) - 0.5).abs();
        let (old, new) = (starts(near), starts(far));
        for i in 0..LAYERS {
            let at = |p: [f32; 2], turn: [f32; 2], per: f32, start: &[f32]| {
                let q = [
                    turn[0] * p[0] + turn[1] * p[1],
                    turn[0] * p[1] - turn[1] * p[0],
                ];
                [q[0] * per + start[0], q[1] * per + start[1]]
            };
            let turn = [TURNS[i].cos(), TURNS[i].sin()];
            let mut both = vec![[
                at(world, turn, 1. / SPANS[i], &old[i][..2]),
                at(local, turn, 1. / SPANS[i], &new[i][..2]),
            ]];
            if let Some([wide, c, s]) = NETS.get(i) {
                both.push([
                    at(world, [*c, -s], 1. / wide, &old[i][2..]),
                    at(local, [*c, -s], 1. / wide, &new[i][2..]),
                ]);
            }
            for [a, b] in both {
                assert!(differ(a[0], b[0]) < 0.02 && differ(a[1], b[1]) < 0.02);
            }
        }
        let source = include_str!("../shaders/top/water_caustic.wgsl");
        assert!(source.contains("const NET_WIDE = vec2(5.3, 7.9);"));
        assert!(source.contains("vec2(0.809 * p.x - 0.588 * p.y, 0.588 * p.x + 0.809 * p.y)"));
    }
}
