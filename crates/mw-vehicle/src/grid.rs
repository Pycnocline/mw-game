//! 载具的格子：增删、相连判定和质量分布。
use crate::cell::{Cell, Cell3, Part, DIRS};
use crate::dense::Dense;
use std::collections::BTreeMap;

/// 一套静止格子。遍历顺序固定，结果不随插入先后变化。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    cells: BTreeMap<Cell3, Cell>,
}

/// 质量、质心和绕质心的转动惯量（对称矩阵：xx yy zz xy xz yz）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// 总质量。
    pub mass: f32,
    /// 质心，格子坐标。
    pub center: [f32; 3],
    /// 绕质心的惯量。
    pub inertia: [f32; 6],
}

/// 隔着一条棱的 12 个邻格。
const EDGES: [Cell3; 12] = [
    [1, 1, 0],
    [1, -1, 0],
    [-1, 1, 0],
    [-1, -1, 0],
    [1, 0, 1],
    [1, 0, -1],
    [-1, 0, 1],
    [-1, 0, -1],
    [0, 1, 1],
    [0, 1, -1],
    [0, -1, 1],
    [0, -1, -1],
];

fn cloth(g: &BTreeMap<Cell3, Cell>, at: Cell3) -> bool {
    g.get(&at).is_some_and(|c| c.part == Part::Envelope)
}

pub(crate) fn step(c: Cell3, d: Cell3) -> Cell3 {
    [c[0] + d[0], c[1] + d[1], c[2] + d[2]]
}

pub(crate) fn mid(c: Cell3) -> [f32; 3] {
    c.map(|v| v as f32 + 0.5)
}

impl Grid {
    /// 空格子。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 放一格，返回原来那一格。
    pub fn set(&mut self, at: Cell3, cell: Cell) -> Option<Cell> {
        self.cells.insert(at, cell)
    }

    /// 拿走一格。
    pub fn remove(&mut self, at: Cell3) -> Option<Cell> {
        self.cells.remove(&at)
    }

    /// 放上或拿走一格，返回原来那一格。
    pub(crate) fn put(&mut self, at: Cell3, cell: Option<Cell>) -> Option<Cell> {
        match cell {
            Some(c) => self.set(at, c),
            None => self.remove(at),
        }
    }

    /// 有实心方块也有重量，撑得起一个刚体。
    pub(crate) fn is_body(&self) -> bool {
        self.iter().any(|(_, c)| c.solid) && self.mass().is_some()
    }

    /// 某格。
    #[must_use]
    pub fn get(&self, at: Cell3) -> Option<&Cell> {
        self.cells.get(&at)
    }

    /// 格数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// 是否一格也没有。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// 按坐标顺序遍历。
    pub fn iter(&self) -> impl Iterator<Item = (Cell3, &Cell)> {
        self.cells.iter().map(|(k, v)| (*k, v))
    }

    /// 包围盒：最小格和最大格（都包含在内）。空格子返回 `None`。
    #[must_use]
    pub fn bounds(&self) -> Option<(Cell3, Cell3)> {
        let first = *self.cells.keys().next()?;
        Some(self.cells.keys().fold((first, first), |(lo, hi), c| {
            (
                std::array::from_fn(|i| lo[i].min(c[i])),
                std::array::from_fn(|i| hi[i].max(c[i])),
            )
        }))
    }

    /// 质量分布。空格子，或有哪一格的质量是负数、不是有限数时返回 `None`。
    #[must_use]
    pub fn mass(&self) -> Option<Mass> {
        let (mut m, mut s) = (0.0f64, [0.0f64; 3]);
        for (c, cell) in self.iter() {
            let w = f64::from(cell.mass);
            if !w.is_finite() || w < 0.0 {
                return None;
            }
            m += w;
            let p = mid(c);
            for i in 0..3 {
                s[i] += w * f64::from(p[i]);
            }
        }
        if m <= 0.0 {
            return None;
        }
        let g = s.map(|v| v / m);
        let mut t = [0.0f64; 6];
        for (c, cell) in self.iter() {
            let (w, p) = (f64::from(cell.mass), mid(c));
            let [x, y, z] = std::array::from_fn(|i| f64::from(p[i]) - g[i]);
            // 每格自身是边长 1 的立方体，绕自己中心的惯量是 m/6。
            t[0] += w * (y * y + z * z + 1.0 / 6.0);
            t[1] += w * (x * x + z * z + 1.0 / 6.0);
            t[2] += w * (x * x + y * y + 1.0 / 6.0);
            t[3] -= w * x * y;
            t[4] -= w * x * z;
            t[5] -= w * y * z;
        }
        Some(Mass {
            mass: m as f32,
            center: g.map(|v| v as f32),
            inertia: t.map(|v| v as f32),
        })
    }

    /// 是否连成一整块，规则同 [`Grid::split`]。比拆开快得多，改一格后先问它。
    #[must_use]
    pub fn is_whole(&self) -> bool {
        let Some(dense) = Dense::new(self) else {
            return true;
        };
        let near = dense.strides();
        let edges = EDGES.map(|d| dense.stride(d));
        let mut seen = vec![false; dense.len()];
        let Some(first) = self.cells.keys().next().map(|&c| dense.slot(c)) else {
            return true;
        };
        seen[first] = true;
        let (mut todo, mut count) = (vec![first], 1);
        while let Some(i) = todo.pop() {
            let mut reach = |j: usize| {
                if !seen[j] {
                    seen[j] = true;
                    count += 1;
                    todo.push(j);
                }
            };
            for j in near.map(|d| i.wrapping_add_signed(d)) {
                if dense.full(j) {
                    reach(j);
                }
            }
            if dense.cloth(i) {
                for j in edges.map(|d| i.wrapping_add_signed(d)) {
                    if dense.cloth(j) {
                        reach(j);
                    }
                }
            }
        }
        count == self.len()
    }

    /// 按相连拆成几块：面贴着就算连着，气囊布之间棱贴着也算，斜着铺的气囊才不会散架。
    /// 最大的在前；一样大时按最小格坐标排。
    #[must_use]
    pub fn split(&self) -> Vec<Grid> {
        let mut left = self.cells.clone();
        let mut out: Vec<Grid> = Vec::new();
        while let Some((c, cell)) = left.pop_first() {
            let mut part = Grid::new();
            part.set(c, cell);
            let mut todo = vec![c];
            while let Some(c) = todo.pop() {
                for d in DIRS {
                    let n = step(c, d);
                    if let Some(cell) = left.remove(&n) {
                        part.set(n, cell);
                        todo.push(n);
                    }
                }
                if !cloth(&part.cells, c) {
                    continue;
                }
                for n in EDGES.map(|d| step(c, d)) {
                    if cloth(&left, n) {
                        if let Some(cell) = left.remove(&n) {
                            part.set(n, cell);
                            todo.push(n);
                        }
                    }
                }
            }
            out.push(part);
        }
        out.sort_by_key(|g| std::cmp::Reverse(g.len()));
        out
    }
}
