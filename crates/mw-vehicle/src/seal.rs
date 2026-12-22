//! 船舱和气室：哪些空格水灌不进来，灌进来要先漫过多高的边沿。
//!
//! 对包围盒外一圈做“最低边沿”搜索：每个空格求出从外面走到它，路上最高点最低能是多少。
//! 边沿高于自己的空格是舱室，水面没过边沿才进水；怎么走都进不来的是密闭室。
use crate::cell::{Cell3, Part, DIRS};
use crate::grid::{step, Grid};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// 一个共用同一处边沿的舱室。
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    /// 水从这一格漫进来；密闭室为 `None`。
    pub lip: Option<Cell3>,
    /// 舱室里的空格。
    pub cells: Vec<Cell3>,
    /// 外皮多半是气囊布的密闭室，加热后有升力。
    pub gas: bool,
}

/// 找出所有舱室。用时和内存与包围盒的体积成正比。
#[must_use]
pub fn rooms(grid: &Grid) -> Vec<Room> {
    let Some((lo, hi)) = grid.bounds() else {
        return Vec::new();
    };
    let size: [usize; 3] = std::array::from_fn(|i| (hi[i] - lo[i] + 3) as usize);
    let index = |c: Cell3| -> Option<usize> {
        let v: [i32; 3] = std::array::from_fn(|i| c[i] - lo[i] + 1);
        (0..3)
            .all(|i| v[i] >= 0 && (v[i] as usize) < size[i])
            .then(|| (v[0] as usize * size[1] + v[1] as usize) * size[2] + v[2] as usize)
    };
    let at = |i: usize| -> Cell3 {
        let (z, r) = (i % size[2], i / size[2]);
        [
            (r / size[1]) as i32 + lo[0] - 1,
            (r % size[1]) as i32 + lo[1] - 1,
            z as i32 + lo[2] - 1,
        ]
    };
    const WALL: u32 = u32::MAX - 1;
    const NEW: u32 = u32::MAX;
    let mut lip = vec![NEW; size[0] * size[1] * size[2]];
    for (c, cell) in grid.iter() {
        if cell.solid {
            if let Some(i) = index(c) {
                lip[i] = WALL;
            }
        }
    }
    // 外圈都连通，从最低的一角开始即可。
    let mut heap = BinaryHeap::new();
    lip[0] = 0;
    heap.push(Reverse((lo[1] - 1, 0usize)));
    while let Some(Reverse((level, i))) = heap.pop() {
        for d in DIRS {
            let n = step(at(i), d);
            let Some(j) = index(n) else { continue };
            if lip[j] != NEW {
                continue;
            }
            lip[j] = if n[1] >= level { j as u32 } else { lip[i] };
            heap.push(Reverse((level.max(n[1]), j)));
        }
    }
    collect(grid, &lip, WALL, NEW, at, index)
}

fn collect(
    grid: &Grid,
    lip: &[u32],
    wall: u32,
    new: u32,
    at: impl Fn(usize) -> Cell3,
    index: impl Fn(Cell3) -> Option<usize>,
) -> Vec<Room> {
    let mut out: Vec<Room> = Vec::new();
    let mut by_lip = std::collections::BTreeMap::new();
    let mut seen = vec![false; lip.len()];
    for i in 0..lip.len() {
        if lip[i] == wall || seen[i] {
            continue;
        }
        if lip[i] != new {
            let l = lip[i] as usize;
            // 边沿就是自己这一层：没有东西挡水，不算舱室。
            if at(l)[1] > at(i)[1] {
                let k = *by_lip.entry(l).or_insert_with(|| {
                    out.push(Room {
                        lip: Some(at(l)),
                        cells: Vec::new(),
                        gas: false,
                    });
                    out.len() - 1
                });
                out[k].cells.push(at(i));
            }
            continue;
        }
        let (mut cells, mut cloth, mut skin) = (Vec::new(), 0usize, 0usize);
        let mut todo = vec![i];
        seen[i] = true;
        while let Some(k) = todo.pop() {
            cells.push(at(k));
            for d in DIRS {
                let n = step(at(k), d);
                let Some(j) = index(n) else { continue };
                if lip[j] == new && !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                } else if lip[j] == wall {
                    skin += 1;
                    cloth += usize::from(grid.get(n).is_some_and(|c| c.part == Part::Envelope));
                }
            }
        }
        cells.sort_unstable();
        out.push(Room {
            lip: None,
            cells,
            gas: cloth * 2 > skin,
        });
    }
    out
}
