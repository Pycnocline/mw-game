//! 炸得多大用多粗的格子，以及火和烟的快慢。
use glam::Vec3;

/// 最细和最粗的格子边长，单位方块。
pub const FINEST: f32 = 0.25;
pub const WIDEST: f32 = 3.;

/// 快慢和多少，单位是方块和秒。三组数照定稿的样片：一个、一千个、五万个。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    /// 一个炸药胀出多少立方格的热气。
    pub gas: f32,
    /// 胀开持续的秒数。
    pub burst: f32,
    /// 火每秒冷下去的比例。
    pub cool: f32,
    /// 余温每秒散掉的比例，管烟柱能升多高。
    pub fade: f32,
    /// 热气上升的快慢。
    pub rise: f32,
    /// 火舌冲出去多快。
    pub jet: f32,
    /// 烟每秒散掉的比例。
    pub thin: f32,
    /// 翻卷的力度。太大时烟会晃眼。
    pub swirl: f32,
    /// 空气阻力。
    pub drag: f32,
    /// 起爆那一格最多胀多快，每秒几倍。
    pub cap: f32,
    /// 风速。
    pub wind: f32,
}

const MARKS: [(f32, Feel); 3] = [
    (
        0.25,
        Feel {
            gas: 120.,
            burst: 0.055,
            cool: 1.15,
            fade: 0.34,
            rise: 13.,
            jet: 46.,
            thin: 0.3,
            swirl: 4.,
            drag: 0.55,
            cap: 420.,
            wind: 0.74,
        },
    ),
    (
        0.8,
        Feel {
            gas: 6.5,
            burst: 0.1,
            cool: 0.95,
            fade: 0.2,
            rise: 26.,
            jet: 52.,
            thin: 0.3,
            swirl: 8.,
            drag: 0.35,
            cap: 60.,
            wind: 1.7,
        },
    ),
    (
        2.,
        Feel {
            gas: 2.6,
            burst: 0.16,
            cool: 0.7,
            fade: 0.14,
            rise: 36.,
            jet: 75.,
            thin: 0.22,
            swirl: 11.,
            drag: 0.25,
            cap: 30.,
            wind: 2.6,
        },
    ),
];

impl Feel {
    /// 格子边长为 `cell` 时用的数，在样片的三组之间按倍数过渡。
    pub fn of(cell: f32) -> Self {
        let cell = cell.clamp(MARKS[0].0, MARKS[2].0);
        let k = usize::from(cell > MARKS[1].0);
        let ((a, from), (b, to)) = (MARKS[k], MARKS[k + 1]);
        let t = (cell / a).ln() / (b / a).ln();
        let mix = |x: f32, y: f32| x * (y / x).powf(t);
        Self {
            gas: mix(from.gas, to.gas),
            burst: mix(from.burst, to.burst),
            cool: mix(from.cool, to.cool),
            fade: mix(from.fade, to.fade),
            rise: mix(from.rise, to.rise),
            jet: mix(from.jet, to.jet),
            thin: mix(from.thin, to.thin),
            swirl: mix(from.swirl, to.swirl),
            drag: mix(from.drag, to.drag),
            cap: mix(from.cap, to.cap),
            wind: mix(from.wind, to.wind),
        }
    }
}

/// 一堆大约 `charges` 个炸药用多粗的格子。
pub fn cell_for(charges: f32) -> f32 {
    (FINEST + 0.05 * (charges.max(1.).cbrt() - 1.)).clamp(FINEST, WIDEST)
}

/// 场有多大，单位方块。
pub fn reach(cell: f32) -> Vec3 {
    Vec3::from(crate::CELLS.map(|n| n as f32)) * cell
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_samples_are_kept_exactly() {
        for (cell, feel) in MARKS {
            let got = Feel::of(cell);
            assert!((got.gas / feel.gas - 1.).abs() < 1e-4);
            assert!((got.swirl / feel.swirl - 1.).abs() < 1e-4);
        }
        let middle = Feel::of(0.45);
        assert!(middle.gas < 120. && middle.gas > 6.5);
        assert_eq!(Feel::of(9.), Feel::of(2.));
    }

    #[test]
    fn bigger_piles_get_coarser_cells() {
        assert_eq!(cell_for(1.), FINEST);
        assert!((cell_for(1_000.) - 0.7).abs() < 0.01);
        assert!((cell_for(50_000.) - 2.04).abs() < 0.05);
        assert_eq!(cell_for(1e9), WIDEST);
    }
}
