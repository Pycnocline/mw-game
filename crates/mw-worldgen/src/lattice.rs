//! 整数格点插值（terrain-generation.md 第 1 节）。全程整数，向下取整，负坐标一致。

use crate::hash::{below, hash2, hash3};

/// 格点之间沿 x、z 做整数线性插值：a + ⌊(b − a) × 偏移 ÷ 间距⌋。
pub fn lerp_floor(a: i64, b: i64, offset: i64, spacing: i64) -> i64 {
    a + ((b - a) * offset).div_euclid(spacing)
}

/// 坐标所在格点编号与偏移（0..间距−1）。
pub fn cell(coord: i64, spacing: i64) -> (i64, i64) {
    (coord.div_euclid(spacing), coord.rem_euclid(spacing))
}

/// 一层噪声：格点值在 [−amp, amp]，由种子、用途标识和全局格点坐标决定。
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub purpose: u32,
    pub spacing: i64,
    pub amp: i64,
}

impl Layer {
    pub const fn new(purpose: u32, spacing: i64, amp: i64) -> Self {
        Layer {
            purpose,
            spacing,
            amp,
        }
    }

    fn node(&self, seed: i64, gx: i64, gz: i64) -> i64 {
        below(hash2(seed, self.purpose, gx, gz), 2 * self.amp as u64 + 1) as i64 - self.amp
    }

    fn node3(&self, seed: i64, gx: i64, gy: i64, gz: i64) -> i64 {
        below(
            hash3(seed, self.purpose, gx, gy, gz),
            2 * self.amp as u64 + 1,
        ) as i64
            - self.amp
    }

    pub fn sample(&self, seed: i64, x: i64, z: i64) -> i64 {
        let s = self.spacing;
        let ((gx, ox), (gz, oz)) = (cell(x, s), cell(z, s));
        let row = |dz: i64| {
            let a = self.node(seed, gx, gz + dz);
            let b = self.node(seed, gx + 1, gz + dz);
            lerp_floor(a, b, ox, s)
        };
        lerp_floor(row(0), row(1), oz, s)
    }

    /// 三维版本，用于洞穴。先沿 x、再沿 z、最后沿 y。
    pub fn sample3(&self, seed: i64, x: i64, y: i64, z: i64) -> i64 {
        let s = self.spacing;
        let ((gx, ox), (gy, oy), (gz, oz)) = (cell(x, s), cell(y, s), cell(z, s));
        let plane = |dy: i64| {
            let row = |dz: i64| {
                let a = self.node3(seed, gx, gy + dy, gz + dz);
                let b = self.node3(seed, gx + 1, gy + dy, gz + dz);
                lerp_floor(a, b, ox, s)
            };
            lerp_floor(row(0), row(1), oz, s)
        };
        lerp_floor(plane(0), plane(1), oy, s)
    }
}

/// 若干层相加。
pub fn sum_layers(layers: &[Layer], seed: i64, x: i64, z: i64) -> i64 {
    layers.iter().map(|l| l.sample(seed, x, z)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_interpolation_examples() {
        // 间距 16，四角 (0,0)=64 (16,0)=72 (0,16)=60 (16,16)=68
        assert_eq!(lerp_floor(64, 72, 4, 16), 66);
        let top = lerp_floor(64, 72, 4, 16);
        let bottom = lerp_floor(60, 68, 4, 16);
        assert_eq!((top, bottom), (66, 62));
        assert_eq!(lerp_floor(top, bottom, 8, 16), 64);
        assert_eq!(lerp_floor(72, 64, 6, 16), 69);
        assert_eq!(lerp_floor(72, 64, 5, 16), 69);
    }

    #[test]
    fn negative_cells_floor() {
        assert_eq!(cell(-1, 16), (-1, 15));
        assert_eq!(cell(-16, 16), (-1, 0));
        assert_eq!(cell(-17, 16), (-2, 15));
    }

    #[test]
    fn exact_at_nodes_and_bounded() {
        let l = Layer::new(9, 16, 20);
        for gx in -3..3 {
            for gz in -3..3 {
                assert_eq!(l.sample(5, gx * 16, gz * 16), l.node(5, gx, gz));
            }
        }
        for x in -50..50 {
            let v = l.sample(5, x, 3 - x);
            assert!((-20..=20).contains(&v));
            let w = l.sample3(5, x, x / 2, -x);
            assert!((-20..=20).contains(&w));
        }
    }

    #[test]
    fn adjacent_samples_are_continuous() {
        let l = Layer::new(2, 32, 40);
        for x in -100..100 {
            assert!((l.sample(1, x, 7) - l.sample(1, x + 1, 7)).abs() <= 3);
        }
    }
}
