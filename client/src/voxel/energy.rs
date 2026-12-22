//! 能量特效的画面数据：发光的球和光束。纯数据，图形后端照着画。

/// 一段发光体。两端重合时是一个光球，否则是一根光束。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyBeam {
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// 光晕半径，格。
    pub radius: f32,
    pub color: [f32; 3],
}

const GOLD: [f32; 3] = [1.0, 0.62, 0.18];
const WHITE_GOLD: [f32; 3] = [1.0, 0.9, 0.62];
const BLUE: [f32; 3] = [0.35, 0.75, 1.0];

/// 一台点着的恒星熔炉：炉心光球、冲天和落地两道光柱、四根斜臂射向炉心的光束。
/// `core` 是炉心所在的格子。四根斜臂转 90° 后重合，所以与朝向无关。
pub fn star_forge(core: [i32; 3]) -> Vec<EnergyBeam> {
    let c = core.map(|v| v as f32 + 0.5);
    let beam = |from: [f32; 3], to: [f32; 3], radius, color| EnergyBeam {
        from: [c[0] + from[0], c[1] + from[1], c[2] + from[2]],
        to: [c[0] + to[0], c[1] + to[1], c[2] + to[2]],
        radius,
        color,
    };
    let mut out = vec![
        beam([0.; 3], [0.; 3], 27., GOLD),
        beam([0., 9., 0.], [0., 130., 0.], 3.6, WHITE_GOLD),
        beam([0., -102., 0.], [0., -9., 0.], 2.8, WHITE_GOLD),
    ];
    // 斜臂的箍在对角方向半径 18 处。
    let r = 18. * std::f32::consts::FRAC_1_SQRT_2;
    for (x, z) in [(r, r), (-r, r), (-r, -r), (r, -r)] {
        out.push(beam([x, 0., z], [0.; 3], 2.4, BLUE));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beams_are_centred_on_the_core_cell() {
        let beams = star_forge([10, 200, -4]);
        assert_eq!(beams.len(), 7);
        assert_eq!(beams[0].from, [10.5, 200.5, -3.5]);
        assert_eq!(beams[0].from, beams[0].to);
        assert!(beams.iter().all(|b| b.radius > 0.));
    }
}
