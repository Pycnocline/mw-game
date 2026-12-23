//! 能量特效的画面数据：发光的球和光束。纯数据，图形后端照着画。

/// 一段发光体。平铺的是一片光，两端重合时是一个光球，否则是一根光束。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyBeam {
    pub from: [f64; 3],
    pub to: [f64; 3],
    /// 光晕半径，格。
    pub radius: f32,
    pub color: [f32; 3],
    /// 平铺在 `from` 处的一片圆形的光。
    pub flat: bool,
}

const GOLD: [f32; 3] = [1.0, 0.62, 0.18];
const WHITE_GOLD: [f32; 3] = [1.0, 0.9, 0.62];
const BLUE: [f32; 3] = [0.35, 0.75, 1.0];
/// 水下燃料的蓝光。
const POOL_BLUE: [f32; 3] = [0.10, 0.48, 1.0];

/// 堆芯水池水面上的蓝光。`cell` 是水面那一格，`strength` 是 0..=1 的功率；停堆时没有。
pub fn pool_glow(cell: [i64; 3], radius: f32, strength: f32) -> Option<EnergyBeam> {
    // 比水面（方块顶下一点）略高，不和水面抢深度。
    let at = [
        cell[0] as f64 + 0.5,
        cell[1] as f64 + 0.95,
        cell[2] as f64 + 0.5,
    ];
    // 低功率也看得出在烧，所以不从零起。
    let power = 0.4 + 0.6 * strength.min(1.);
    (strength > 0.).then(|| EnergyBeam {
        from: at,
        to: at,
        radius,
        color: POOL_BLUE.map(|c| c * power),
        flat: true,
    })
}

/// 一台点着的恒星熔炉：炉心光球、冲天和落地两道光柱、四根斜臂射向炉心的光束。
/// `core` 是炉心所在的格子。四根斜臂转 90° 后重合，所以与朝向无关。
pub fn star_forge(core: [i64; 3]) -> Vec<EnergyBeam> {
    let c = core.map(|v| v as f64 + 0.5);
    let beam = |from: [f64; 3], to: [f64; 3], radius, color| EnergyBeam {
        from: [c[0] + from[0], c[1] + from[1], c[2] + from[2]],
        to: [c[0] + to[0], c[1] + to[1], c[2] + to[2]],
        radius,
        color,
        flat: false,
    };
    let mut out = vec![
        beam([0.; 3], [0.; 3], 27., GOLD),
        beam([0., 9., 0.], [0., 130., 0.], 3.6, WHITE_GOLD),
        beam([0., -102., 0.], [0., -9., 0.], 2.8, WHITE_GOLD),
    ];
    // 斜臂的箍在对角方向半径 18 处。
    let r = 18. * std::f64::consts::FRAC_1_SQRT_2;
    for (x, z) in [(r, r), (-r, r), (-r, -r), (r, -r)] {
        out.push(beam([x, 0., z], [0.; 3], 2.4, BLUE));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_glows_with_its_power_and_not_at_all_when_shut_down() {
        assert_eq!(pool_glow([0, 60, 0], 9., 0.), None);
        let low = pool_glow([-3, 60, 7], 9., 0.05).unwrap();
        let full = pool_glow([-3, 60, 7], 9., 1.).unwrap();
        assert_eq!(full.from, [-2.5, 60.95, 7.5]);
        assert_eq!(full.color, POOL_BLUE);
        assert!(low.color[2] < full.color[2] && low.color[2] > 0.3);
    }

    #[test]
    fn beams_are_centred_on_the_core_cell() {
        let beams = star_forge([10, 200, -4]);
        assert_eq!(beams.len(), 7);
        assert_eq!(beams[0].from, [10.5, 200.5, -3.5]);
        assert_eq!(beams[0].from, beams[0].to);
        assert!(beams.iter().all(|b| b.radius > 0.));
    }

    #[test]
    fn far_coordinates_keep_half_block_precision() {
        let far = 99_900_000_000i64;
        let glow = pool_glow([far, 60, -far], 9., 1.).unwrap();
        assert_eq!(glow.from[0] - far as f64, 0.5);
        assert_eq!(glow.from[2] + far as f64, 0.5);
        let beams = star_forge([far, 200, -far]);
        assert_eq!(beams[0].from[0] - far as f64, 0.5);
        assert_eq!(beams[0].from[2] + far as f64, 0.5);
    }
}
