//! 整数格点插值（terrain-generation.md 第 1 节）。全程整数，向下取整，负坐标一致。

use crate::access::SIZE;
use crate::hash::{below, Partial, GENERATOR_VERSION};

/// 格点之间沿 x、z 做整数线性插值：a + ⌊(b − a) × 偏移 ÷ 间距⌋。
pub fn lerp_floor(a: i64, b: i64, offset: i64, spacing: i64) -> i64 {
    a + ((b - a) * offset).div_euclid(spacing)
}

/// 坐标所在格点编号与偏移（0..间距−1）。
pub fn cell(coord: i64, spacing: i64) -> (i64, i64) {
    (coord.div_euclid(spacing), coord.rem_euclid(spacing))
}

/// 一层噪声：格点值在 [−amp, amp]，由生成器版本、种子、用途标识和全局格点坐标决定。
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    /// 生成器版本。`Layer::new` 固定取 [`GENERATOR_VERSION`]。
    pub version: u32,
    pub purpose: u32,
    pub spacing: i64,
    pub amp: i64,
}

impl Layer {
    pub const fn new(purpose: u32, spacing: i64, amp: i64) -> Self {
        Self::new_versioned(GENERATOR_VERSION, purpose, spacing, amp)
    }

    /// 构造绑定到显式生成器版本的噪声层，避免新旧版本共享散列流。
    pub const fn new_versioned(version: u32, purpose: u32, spacing: i64, amp: i64) -> Self {
        Layer {
            version,
            purpose,
            spacing,
            amp,
        }
    }

    /// 散列值换成格点值。
    fn level(&self, h: Partial) -> i64 {
        below(h.value(), 2 * self.amp as u64 + 1) as i64 - self.amp
    }

    pub fn sample(&self, seed: i64, x: i64, z: i64) -> i64 {
        let s = self.spacing;
        let ((gx, ox), (gz, oz)) = (cell(x, s), cell(z, s));
        let start = Partial::new_versioned(self.version, seed, self.purpose);
        let (west, east) = (start.with(gx).with(0), start.with(gx + 1).with(0));
        let row = |gz: i64| lerp_floor(self.level(west.with(gz)), self.level(east.with(gz)), ox, s);
        lerp_floor(row(gz), row(gz + 1), oz, s)
    }

    /// 三维版本，用于洞穴。先沿 x、再沿 z、最后沿 y。
    pub fn sample3(&self, seed: i64, x: i64, y: i64, z: i64) -> i64 {
        let s = self.spacing;
        let ((gx, ox), (gy, oy), (gz, oz)) = (cell(x, s), cell(y, s), cell(z, s));
        let start = Partial::new_versioned(self.version, seed, self.purpose);
        let (west, east) = (start.with(gx), start.with(gx + 1));
        let plane = |gy: i64| {
            let (west, east) = (west.with(gy), east.with(gy));
            let row =
                |gz: i64| lerp_floor(self.level(west.with(gz)), self.level(east.with(gz)), ox, s);
            lerp_floor(row(gz), row(gz + 1), oz, s)
        };
        lerp_floor(plane(gy), plane(gy + 1), oy, s)
    }

    /// 准备一个区块范围内要用的三维格点，之后逐列取值不再算散列。`origin` 是区块最小角。
    pub fn block3(&self, seed: i64, origin: [i64; 3]) -> Block3 {
        let first = origin.map(|v| v.div_euclid(self.spacing));
        let last = origin.map(|v| (v + SIZE - 1).div_euclid(self.spacing) + 1);
        let count: [usize; 3] = std::array::from_fn(|i| (last[i] - first[i] + 1) as usize);
        let start = Partial::new_versioned(self.version, seed, self.purpose);
        let mut nodes = Vec::with_capacity(count.iter().product());
        for gx in first[0]..=last[0] {
            for gy in first[1]..=last[1] {
                let h = start.with(gx).with(gy);
                nodes.extend((first[2]..=last[2]).map(|gz| self.level(h.with(gz))));
            }
        }
        Block3 {
            spacing: self.spacing,
            first,
            count,
            nodes,
        }
    }
}

/// 一个区块范围内的三维格点值，见 [`Layer::block3`]。
pub struct Block3 {
    spacing: i64,
    /// 各轴第一个格点的编号。
    first: [i64; 3],
    /// 各轴的格点数。
    count: [usize; 3],
    /// 按 x、y、z 的次序排，z 变得最快。
    nodes: Vec<i64>,
}

impl Block3 {
    /// 取出一列。`x`、`z` 必须在区块范围内。
    pub fn column(&self, x: i64, z: i64) -> Column3 {
        let s = self.spacing;
        let ((gx, ox), (gz, oz)) = (cell(x, s), cell(z, s));
        let (ix, iz) = ((gx - self.first[0]) as usize, (gz - self.first[2]) as usize);
        let node = |ix: usize, iy: usize, iz: usize| {
            self.nodes[(ix * self.count[1] + iy) * self.count[2] + iz]
        };
        let mut planes = [0; SIZE as usize + 1];
        for (iy, plane) in planes[..self.count[1]].iter_mut().enumerate() {
            let row = |iz| lerp_floor(node(ix, iy, iz), node(ix + 1, iy, iz), ox, s);
            *plane = lerp_floor(row(iz), row(iz + 1), oz, s);
        }
        Column3 {
            spacing: s,
            first: self.first[1],
            planes,
        }
    }
}

/// 一列在各层格点高度上的值，中间的高度再插值一次。
pub struct Column3 {
    spacing: i64,
    first: i64,
    planes: [i64; SIZE as usize + 1],
}

impl Column3 {
    /// 与 [`Layer::sample3`] 结果相同。`y` 必须在区块范围内。
    pub fn at(&self, y: i64) -> i64 {
        let (gy, oy) = cell(y, self.spacing);
        let i = (gy - self.first) as usize;
        lerp_floor(self.planes[i], self.planes[i + 1], oy, self.spacing)
    }
}

/// 若干层相加。
pub fn sum_layers(layers: &[Layer], seed: i64, x: i64, z: i64) -> i64 {
    layers.iter().map(|l| l.sample(seed, x, z)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::{hash2, hash3};

    /// 照文档逐个格点取散列的写法，用来核对共用中间结果的写法。
    fn plain3(l: &Layer, seed: i64, [x, y, z]: [i64; 3]) -> i64 {
        let s = l.spacing;
        let ((gx, ox), (gy, oy), (gz, oz)) = (cell(x, s), cell(y, s), cell(z, s));
        let node = |x, y, z| below(hash3(seed, l.purpose, x, y, z), 2 * l.amp as u64 + 1) as i64;
        let row = |y, z| lerp_floor(node(gx, y, z) - l.amp, node(gx + 1, y, z) - l.amp, ox, s);
        let plane = |y| lerp_floor(row(y, gz), row(y, gz + 1), oz, s);
        lerp_floor(plane(gy), plane(gy + 1), oy, s)
    }

    #[test]
    fn shared_nodes_give_the_same_values_as_single_samples() {
        for (spacing, amp) in [(1, 7), (5, 40), (16, 100), (24, 100), (40, 100)] {
            let l = Layer::new(0x401, spacing, amp);
            for o in [[-16, 0, 32], [48, -32, -48], [0, 16, 0], [-64, 112, 80]] {
                let block = l.block3(-17, o);
                for x in o[0]..o[0] + SIZE {
                    for z in o[2]..o[2] + SIZE {
                        let column = block.column(x, z);
                        for y in o[1]..o[1] + SIZE {
                            let want = plain3(&l, -17, [x, y, z]);
                            assert_eq!(column.at(y), want, "{spacing} {x} {y} {z}");
                            assert_eq!(l.sample3(-17, x, y, z), want);
                        }
                    }
                }
            }
        }
    }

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
                let node = below(hash2(5, 9, gx, gz), 41) as i64 - 20;
                assert_eq!(l.sample(5, gx * 16, gz * 16), node);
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

    #[test]
    fn versioned_layer_keeps_v1_and_diverges_for_v2() {
        let v1 = Layer::new(0xD00, 64, 100);
        let v1_explicit = Layer::new_versioned(1, 0xD00, 64, 100);
        let v2 = Layer::new_versioned(2, 0xD00, 64, 100);
        assert_eq!(v1.sample(42, 19, -37), v1_explicit.sample(42, 19, -37));
        assert_eq!(
            v1.sample3(42, 19, 11, -37),
            v1_explicit.sample3(42, 19, 11, -37)
        );
        assert_ne!(v1.sample(42, 19, -37), v2.sample(42, 19, -37));
        assert_ne!(v1.sample3(42, 19, 11, -37), v2.sample3(42, 19, 11, -37));
    }
}
