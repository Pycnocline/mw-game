//! 整机的真实外形：把 `data/shapes/` 里的几何部件按格切成盒子，交给 [`mw_world::Hull`]。
//!
//! 部件由 `tools/gen_bodies.py` 从造型脚本导出，单位 1/16 格，静止的部件挡人，
//! 会动的只在停着的位置让准星点中，所以看到的和撞到的是同一份东西。圆筒和斜放的盒子切成 [`STRIP`] 厚的薄片，厚度方向上精确。
//! 切片规则和脚本里的 `pieces` 一致，脚本据此决定哪些格子要占。

use mw_world::hull::HullCell;
use mw_world::state::{Aabb, UNITS};
use mw_world::Hull;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

/// `data/shapes/` 下全部文件接在一起。每台机器一行“方块名……”，下面每行一个部件：
/// 种类（`s` 挡人，`c` 还能爬，`m` 会动、不挡人但点得中）、拉伸轴、起止，再是截面：
/// `b 中心两数 半宽两数 角度` 或 `d 圆心两数 半径 内半径`。
const DRAWN: &str = include_str!(concat!(env!("OUT_DIR"), "/shapes.txt"));

/// 一格多少个造型单位。
const CELL: f32 = 16.;
/// 弧面和斜面切多厚一片，造型单位。
const STRIP: f32 = 2.;

/// 截面，两个坐标按拉伸轴之后的两根轴排（x 之后是 y、z，y 之后是 z、x，z 之后是 x、y）。
#[derive(Clone, Copy, Debug)]
enum Cut {
    Box {
        mid: [f32; 2],
        half: [f32; 2],
        deg: f32,
    },
    Disc {
        mid: [f32; 2],
        radius: f32,
        hollow: f32,
    },
}

/// 部件拿来做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Solid,
    Climb,
    Moving,
}

/// 沿一根轴拉伸出来的部件。
#[derive(Clone, Copy, Debug)]
struct Solid {
    kind: Kind,
    axis: usize,
    span: [f32; 2],
    cut: Cut,
}

/// 方块 `block`（不带 `base:`）的外形，格子按相对 `home` 的偏移记，`taken` 以外的格子不要。
pub(crate) fn hull_of(block: &str, home: [i32; 3], taken: &[[i32; 3]]) -> Option<Hull> {
    static DATA: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    let lines = DATA.get_or_init(|| sections(DRAWN)).get(block)?;
    let taken: HashSet<_> = taken.iter().collect();
    let mut cells: BTreeMap<[i32; 3], HullCell> = BTreeMap::new();
    for solid in lines.iter().filter_map(|l| parse(l)) {
        solid.pieces(|cell, piece| {
            if !taken.contains(&cell) {
                return;
            }
            let at = std::array::from_fn(|i| cell[i] - home[i]);
            let cell = cells.entry(at).or_default();
            if solid.kind == Kind::Moving {
                return add(&mut cell.moving, piece);
            }
            add(&mut cell.solid, piece);
            if solid.kind == Kind::Climb {
                add(&mut cell.climb, piece);
            }
        });
    }
    Some(Hull::new(cells))
}

fn sections(text: &'static str) -> HashMap<&'static str, Vec<&'static str>> {
    let mut out = HashMap::new();
    for part in text.split("\n\n") {
        let mut lines = part.lines().filter(|l| !l.is_empty());
        let Some(head) = lines.next() else { continue };
        let lines: Vec<_> = lines.collect();
        out.extend(head.split(' ').map(|block| (block, lines.clone())));
    }
    out
}

/// 读一行部件。数据由脚本生成，读不懂的行由测试查出来。
fn parse(line: &str) -> Option<Solid> {
    let words: Vec<_> = line.split(' ').collect();
    let (head, nums) = words.split_at_checked(3)?;
    let nums: Vec<f32> = nums
        .iter()
        .map(|n| n.parse())
        .collect::<Result<_, _>>()
        .ok()?;
    let (span, cut) = match (head[2], &nums[..]) {
        ("b", &[a, b, u, v, hu, hv, deg]) => {
            let (mid, half) = ([u, v], [hu, hv]);
            ([a, b], Cut::Box { mid, half, deg })
        }
        ("d", &[a, b, u, v, radius, hollow]) => {
            let mid = [u, v];
            (
                [a, b],
                Cut::Disc {
                    mid,
                    radius,
                    hollow,
                },
            )
        }
        _ => return None,
    };
    Some(Solid {
        kind: match head[0] {
            "c" => Kind::Climb,
            "m" => Kind::Moving,
            _ => Kind::Solid,
        },
        axis: "xyz".find(head[1])?,
        span,
        cut,
    })
}

impl Cut {
    /// 截面在第二个坐标上的范围。
    fn tall(&self) -> [f32; 2] {
        let (mid, half) = match *self {
            Cut::Box { mid, half, deg } => {
                let (s, c) = deg.to_radians().sin_cos();
                (mid[1], half[0] * s.abs() + half[1] * c.abs())
            }
            Cut::Disc { mid, radius, .. } => (mid[1], radius),
        };
        [mid - half, mid + half]
    }

    /// 第二个坐标为 `v` 的那条线穿过截面的一段或两段。
    fn chords(&self, v: f32) -> [Option<[f32; 2]>; 2] {
        match *self {
            Cut::Box { mid, half, deg } => {
                let (s, c) = deg.to_radians().sin_cos();
                let v = v - mid[1];
                let mut cut = [f32::MIN, f32::MAX];
                // 转回盒子自己的坐标后两个方向都要在半宽以内。
                for (slope, at, half) in [(c, v * s, half[0]), (-s, v * c, half[1])] {
                    if slope.abs() < 1e-4 {
                        if at.abs() > half {
                            return [None, None];
                        }
                        continue;
                    }
                    let (a, b) = ((-half - at) / slope, (half - at) / slope);
                    cut = [cut[0].max(a.min(b)), cut[1].min(a.max(b))];
                }
                [
                    (cut[0] < cut[1]).then_some([mid[0] + cut[0], mid[0] + cut[1]]),
                    None,
                ]
            }
            Cut::Disc {
                mid,
                radius,
                hollow,
            } => {
                let reach = |r: f32| (r * r - (v - mid[1]).powi(2)).max(0.).sqrt();
                let (far, near) = (reach(radius), reach(hollow));
                if near == 0. {
                    return [Some([mid[0] - far, mid[0] + far]), None];
                }
                [
                    Some([mid[0] - far, mid[0] - near]),
                    Some([mid[0] + near, mid[0] + far]),
                ]
            }
        }
    }

    /// 四边都贴着坐标轴，不用切片。
    fn square(&self) -> bool {
        matches!(self, Cut::Box { deg, .. } if deg % 90. == 0.)
    }
}

impl Solid {
    /// 逐格给出这个部件的盒子，两角是格内的造型单位。
    fn pieces(&self, mut out: impl FnMut([i32; 3], [[f32; 3]; 2])) {
        let (a, u, v) = (self.axis, (self.axis + 1) % 3, (self.axis + 2) % 3);
        let [low, high] = self.cut.tall();
        let mut from = low;
        while from < high - 1e-3 {
            // 片的边界对齐格子，直边的盒子只在格子边界上断开。
            let step = if self.cut.square() { CELL } else { STRIP };
            let to = (((from + 1e-3) / step).floor() * step + step).min(high);
            for [near, far] in self.cut.chords((from + to) / 2.).into_iter().flatten() {
                for i in cells(self.span) {
                    for j in cells([near, far]) {
                        let k = ((from + to) / 2. / CELL).floor() as i32;
                        let (mut cell, mut lo, mut hi) = ([0; 3], [0.; 3], [0.; 3]);
                        for (axis, n, range) in
                            [(a, i, self.span), (u, j, [near, far]), (v, k, [from, to])]
                        {
                            let base = n as f32 * CELL;
                            cell[axis] = n;
                            lo[axis] = (range[0] - base).max(0.);
                            hi[axis] = (range[1] - base).min(CELL);
                        }
                        out(cell, [lo, hi]);
                    }
                }
            }
            from = to;
        }
    }
}

/// 一段范围碰到的格子。
fn cells([lo, hi]: [f32; 2]) -> std::ops::Range<i32> {
    ((lo + 1e-3) / CELL).floor() as i32..((hi - 1e-3) / CELL).ceil() as i32
}

/// 把一片并进一格：已经盖住的不加，首尾相接的合成一个。
fn add(boxes: &mut Vec<Aabb>, [lo, hi]: [[f32; 3]; 2]) {
    let unit = f32::from(UNITS) / CELL;
    let mut new = Aabb::new(
        lo.map(|x| (x * unit).round() as u8),
        hi.map(|x| (x * unit).round() as u8),
    );
    for i in 0..3 {
        // 薄片至少留一个单位厚。
        if new.min[i] == new.max[i] {
            match new.max[i] < UNITS {
                true => new.max[i] += 1,
                false => new.min[i] -= 1,
            }
        }
    }
    let holds = |a: &Aabb, b: &Aabb| (0..3).all(|i| a.min[i] <= b.min[i] && a.max[i] >= b.max[i]);
    loop {
        if boxes.iter().any(|b| holds(b, &new)) {
            return;
        }
        boxes.retain(|b| !holds(&new, b));
        let Some(n) = boxes.iter().position(|b| joins(b, &new)) else {
            break;
        };
        let old = boxes.swap_remove(n);
        new = Aabb::new(
            std::array::from_fn(|i| old.min[i].min(new.min[i])),
            std::array::from_fn(|i| old.max[i].max(new.max[i])),
        );
    }
    boxes.push(new);
}

/// 两个盒子只在一根轴上不同，并且连着。
fn joins(a: &Aabb, b: &Aabb) -> bool {
    let same = |i: usize| a.min[i] == b.min[i] && a.max[i] == b.max[i];
    (0..3)
        .any(|i| (0..3).all(|o| o == i || same(o)) && a.min[i] <= b.max[i] && b.min[i] <= a.max[i])
}

#[cfg(test)]
mod tests;
