//! 准星目标的线框：沿方块实际形状（若干盒子的并集）的外轮廓画细线，
//! 盒子之间的内部接缝不画。

use super::Cube;

/// 格内坐标 0..=1 的盒子。
pub type LocalBox = ([f32; 3], [f32; 3]);

const T: f32 = 0.012;
const DARK: u32 = 0x0b0f13;

/// 整格方块的盒子。
pub const FULL: LocalBox = ([0.0; 3], [1.0; 3]);

/// 全部盒子的外接盒，空列表按整格。
pub fn bounds(boxes: &[LocalBox]) -> LocalBox {
    boxes
        .iter()
        .copied()
        .reduce(|a, b| {
            (
                std::array::from_fn(|i| a.0[i].min(b.0[i])),
                std::array::from_fn(|i| a.1[i].max(b.1[i])),
            )
        })
        .unwrap_or(FULL)
}

/// 把画在整格表面的标记（裂纹）缩到 `to` 的表面上。
pub fn fit(cubes: &mut [Cube], cell: [i32; 3], to: LocalBox) {
    for c in cubes {
        for (i, &base) in cell.iter().enumerate() {
            let span = to.1[i] - to.0[i];
            let local = c.center[i] - f64::from(base);
            c.center[i] = f64::from(base) + f64::from(to.0[i]) + local * f64::from(span);
            // 条纹的厚度保持不变，只缩长宽。
            if c.size[i] > T {
                c.size[i] *= span;
            }
        }
    }
}

/// 给格 `cell` 里的盒子并集画轮廓。
pub fn outline(cell: [i32; 3], boxes: &[LocalBox], out: &mut Vec<Cube>) {
    // 用盒子的边界切出不均匀网格，记下哪些小格被占。
    let grid: [Vec<f32>; 3] = std::array::from_fn(|a| {
        let mut v: Vec<f32> = boxes.iter().flat_map(|b| [b.0[a], b.1[a]]).collect();
        v.sort_by(f32::total_cmp);
        v.dedup();
        v
    });
    if grid.iter().any(|g| g.len() < 2) {
        return;
    }
    let n: [usize; 3] = std::array::from_fn(|a| grid[a].len() - 1);
    let mut filled = vec![false; n[0] * n[1] * n[2]];
    let index = |a: f32, axis: usize| grid[axis].partition_point(|&x| x < a);
    for (lo, hi) in boxes {
        for x in index(lo[0], 0)..index(hi[0], 0) {
            for y in index(lo[1], 1)..index(hi[1], 1) {
                for z in index(lo[2], 2)..index(hi[2], 2) {
                    filled[(x * n[1] + y) * n[2] + z] = true;
                }
            }
        }
    }
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        for i in 0..grid[a].len() {
            for j in 0..grid[b].len() {
                // 正在延长的一段：起点序号与朝外的偏移方向。
                let mut run: Option<(usize, [i8; 2])> = None;
                for k in 0..=n[axis] {
                    let side = (k < n[axis])
                        .then(|| {
                            let quad = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(da, db)| {
                                let (u, v) = ((i + da).checked_sub(1), (j + db).checked_sub(1));
                                let (Some(u), Some(v)) = (u, v) else {
                                    return false;
                                };
                                if u >= n[a] || v >= n[b] {
                                    return false;
                                }
                                let mut at = [0; 3];
                                (at[axis], at[a], at[b]) = (k, u, v);
                                filled[(at[0] * n[1] + at[1]) * n[2] + at[2]]
                            });
                            edge(quad)
                        })
                        .flatten();
                    if let Some((start, dir)) = run {
                        if side == Some(dir) {
                            continue;
                        }
                        let (from, to) = (grid[axis][start], grid[axis][k]);
                        let mut center = [0.0; 3];
                        center[axis] = (from + to) / 2.0;
                        center[a] = grid[a][i] + f32::from(dir[0]) * T / 2.0;
                        center[b] = grid[b][j] + f32::from(dir[1]) * T / 2.0;
                        let mut size = [T; 3];
                        size[axis] = to - from + T * 2.0;
                        out.push(Cube {
                            center: std::array::from_fn(|c| {
                                f64::from(cell[c]) + f64::from(center[c])
                            }),
                            size,
                            color: DARK,
                            glow: 0.0,
                        });
                    }
                    run = side.map(|d| (k, d));
                }
            }
        }
    }
}

/// 一条网格线周围四个小格（两个方向各分前后）的占用情况决定它是不是轮廓棱，
/// 是则给出朝空处偏移的方向。
fn edge([q00, q10, q01, q11]: [bool; 4]) -> Option<[i8; 2]> {
    let count = [q00, q10, q01, q11].iter().filter(|&&q| q).count();
    let diagonal = count == 2 && q00 == q11;
    if count != 1 && count != 3 && !diagonal {
        return None;
    }
    // 凸棱朝占用格的反向偏，凹棱朝空格偏。
    let sum = |hi: [bool; 2], lo: [bool; 2]| {
        let n = |q: [bool; 2]| i8::from(q[0]) + i8::from(q[1]);
        (n(lo) - n(hi)).signum()
    };
    Some([sum([q10, q11], [q00, q01]), sum([q01, q11], [q00, q10])])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_block_has_twelve_edges_just_outside_its_faces() {
        let mut out = Vec::new();
        outline([2, 0, 3], &[FULL], &mut out);
        assert_eq!(out.len(), 12);
        for c in &out {
            let outside = (0..3)
                .filter(|&i| {
                    let local = c.center[i] - [2.0, 0.0, 3.0][i];
                    !(0.0..=1.0).contains(&local)
                })
                .count();
            assert_eq!(outside, 2);
        }
    }

    #[test]
    fn seams_between_touching_boxes_are_not_drawn() {
        let halves = [
            ([0.0; 3], [0.5, 1.0, 1.0]),
            ([0.5, 0.0, 0.0], [1.0, 1.0, 1.0]),
        ];
        let mut out = Vec::new();
        outline([0; 3], &halves, &mut out);
        assert_eq!(out.len(), 12);
    }

    #[test]
    fn a_step_shape_traces_its_profile() {
        let stairs = [
            ([0.0; 3], [1.0, 0.5, 1.0]),
            ([0.0, 0.5, 0.0], [1.0, 1.0, 0.5]),
        ];
        let mut out = Vec::new();
        outline([0; 3], &stairs, &mut out);
        // 六边形截面的柱体：两端各 6 条，加 6 条沿 x 的棱。
        assert_eq!(out.len(), 18);
    }
}
