//! 船舱和气室：哪些空格水灌不进来，灌进来要先漫过多高的边沿。
//!
//! 对包围盒外一圈做“最低边沿”搜索：每个空格求出从外面走到它，路上最高点最低能是多少。
//! 边沿高于自己的空格是舱室，水面没过边沿才进水；怎么走都进不来的是密闭室。
use crate::cell::{Cell3, DIRS};
use crate::dense::Dense;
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
    Dense::new(grid).map_or_else(Vec::new, |d| rooms_in(&d))
}

/// 挡水的格子。
const WALL: u32 = u32::MAX - 1;
/// 从外面走不到的格子。
const NEW: u32 = u32::MAX;

/// 同 [`rooms`]，格子已经铺开。
pub(crate) fn rooms_in(dense: &Dense) -> Vec<Room> {
    let wall = |i| if dense.solid(i) { WALL } else { NEW };
    let mut lip: Vec<u32> = (0..dense.len()).map(wall).collect();
    let strides = dense.strides();
    // 外圈都连通，从最低的一角开始即可。
    let mut heap = BinaryHeap::new();
    lip[0] = 0;
    heap.push(Reverse((dense.at(0)[1], 0usize)));
    while let Some(Reverse((level, i))) = heap.pop() {
        let c = dense.at(i);
        for (d, stride) in DIRS.iter().zip(strides) {
            let n = step(c, *d);
            if !dense.inside(n) {
                continue;
            }
            let j = i.wrapping_add_signed(stride);
            if lip[j] != NEW {
                continue;
            }
            lip[j] = if n[1] >= level { j as u32 } else { lip[i] };
            heap.push(Reverse((level.max(n[1]), j)));
        }
    }
    collect(dense, &lip)
}

fn collect(dense: &Dense, lip: &[u32]) -> Vec<Room> {
    let mut out: Vec<Room> = Vec::new();
    let mut by_lip = std::collections::BTreeMap::new();
    let mut seen = vec![false; lip.len()];
    let strides = dense.strides();
    for i in 0..lip.len() {
        if lip[i] == WALL || seen[i] {
            continue;
        }
        if lip[i] != NEW {
            let l = lip[i] as usize;
            // 边沿就是自己：没有东西挡水，不算舱室。
            if l == i {
                continue;
            }
            let (edge, own) = (dense.at(l), dense.at(i));
            if edge[1] > own[1] {
                let k = *by_lip.entry(l).or_insert_with(|| {
                    out.push(Room {
                        lip: Some(edge),
                        cells: Vec::new(),
                        gas: false,
                    });
                    out.len() - 1
                });
                out[k].cells.push(own);
            }
            continue;
        }
        let (mut cells, mut cloth, mut skin) = (Vec::new(), 0usize, 0usize);
        let mut todo = vec![i];
        seen[i] = true;
        while let Some(k) = todo.pop() {
            cells.push(dense.at(k));
            // 密闭室不会挨着数组的边，走一步总在里面。
            for j in strides.map(|d| k.wrapping_add_signed(d)) {
                if lip[j] == NEW && !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                } else if lip[j] == WALL {
                    skin += 1;
                    cloth += usize::from(dense.cloth(j));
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
