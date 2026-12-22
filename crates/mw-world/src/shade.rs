//! 整方块面的遮蔽与平滑光照，结果与 [`crate::face::Sampler::face_info_for`] 逐字节相同。
//!
//! 每格的天光、方块光和“是否透光”拼进一个 16 位数，四格相加一次就得到三个和。

use crate::face_buf::{NeighborBuf, BUF3};
use crate::look::{class, Look};

/// 方块光在 [`LightSums`] 里的起始位。四格之和至多 60，占 6 位。
const BLOCK: u32 = 6;
/// 透光格数的起始位。
const OPEN: u32 = 12;

/// 一个面四角的遮蔽、天光与方块光，角的顺序同 [`crate::face::emit_quad`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corners {
    pub(crate) ao: [u8; 4],
    pub(crate) sky: [u8; 4],
    pub(crate) block: [u8; 4],
}

/// 逐格的可加光照：不透明格为 0，其余为 天光 | 方块光 << 6 | 1 << 12。
pub(crate) struct LightSums(Box<[u16; BUF3]>);

/// 四格之和换成平均亮度，0..=255。没有透光格时为 0。
#[inline]
fn average(sum: u16) -> (u8, u8) {
    // 乘 12 / 格数 再除以常数 12，与直接除以格数的取整结果相同。
    const TIMES: [u32; 8] = [0, 12, 6, 4, 3, 0, 0, 0];
    let sum = u32::from(sum);
    let k = 17 * TIMES[(sum >> OPEN) as usize & 7];
    let (sky, block) = (sum & 63, (sum >> BLOCK) & 63);
    ((sky * k / 12) as u8, (block * k / 12) as u8)
}

impl LightSums {
    pub(crate) fn new(buf: &NeighborBuf, looks: &[Look]) -> LightSums {
        let mut out = Box::new([0u16; BUF3]);
        let cells = buf.codes().iter().zip(buf.lights());
        for (slot, (&code, &light)) in out.iter_mut().zip(cells) {
            let light = u16::from(light);
            let open = (light >> 4) | ((light & 15) << BLOCK) | (1 << OPEN);
            *slot = if looks[code as usize].has(class::OPAQUE) {
                0
            } else {
                open
            };
        }
        LightSums(out)
    }

    /// 面前一格下标为 `front`、切线方向下标增量为 `u`、`v` 的面。
    #[inline]
    pub(crate) fn corners(&self, front: usize, u: usize, v: usize) -> Corners {
        let c = &*self.0;
        let mid = c[front];
        let (left, right) = (c[front - u], c[front + u]);
        let (down, up) = (c[front - v], c[front + v]);
        let around = [
            (left, down, c[front - u - v]),
            (right, down, c[front + u - v]),
            (right, up, c[front + u + v]),
            (left, up, c[front - u + v]),
        ];
        // 开阔处九格相同，四角必然一样。
        if around
            .iter()
            .all(|&(a, b, d)| a == mid && b == mid && d == mid)
            && mid != 0
        {
            let (sky, block) = average(mid);
            return Corners {
                ao: [0; 4],
                sky: [sky; 4],
                block: [block; 4],
            };
        }
        let mut out = Corners {
            ao: [0; 4],
            sky: [0; 4],
            block: [0; 4],
        };
        for (k, (s1, s2, corner)) in around.into_iter().enumerate() {
            let shut = |cell: u16| 1 - (cell >> OPEN) as u8;
            let sides = shut(s1) + shut(s2);
            out.ao[k] = if sides == 2 { 3 } else { sides + shut(corner) };
            (out.sky[k], out.block[k]) = average(mid + s1 + s2 + corner);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_matches_plain_division_for_every_sum() {
        for open in 1..=4u32 {
            for total in 0..=15 * open {
                let sum = total | ((15 * open - total) << BLOCK) | (open << OPEN);
                let want = |t: u32| (t * 17 / open) as u8;
                assert_eq!(average(sum as u16), (want(total), want(15 * open - total)));
            }
        }
        assert_eq!(average(0), (0, 0));
    }
}
