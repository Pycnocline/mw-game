//! 整机各格退回主格的路。

use super::{Cell, HEIGHT, REACH};
use std::collections::VecDeque;

/// 一步能退的全部格数。
pub(super) fn steps() -> impl Iterator<Item = [i32; 3]> {
    let across = || -REACH..=REACH;
    (0..HEIGHT)
        .flat_map(move |y| across().flat_map(move |z| across().map(move |x| [x, y, z])))
        .filter(|s| *s != [0; 3])
}

/// 给每一格找好退回主格的路：离主格近的直接退到主格，远的退到已经通了的那一格。
pub(super) fn linked(cells: &[[i32; 3]]) -> Result<Vec<Cell>, [i32; 3]> {
    let mut left = Marks::new(cells);
    left.take([0; 3]);
    let mut out = Vec::with_capacity(cells.len());
    let mut open = VecDeque::from([[0; 3]]);
    // 全找到就停：多数格子一步就能到主格，不必再从每一格出发试一遍。
    while let Some(from) = open.pop_front().filter(|_| left.count > 0) {
        for link in steps() {
            let at = std::array::from_fn(|i| from[i] + link[i]);
            if left.take(at) {
                open.push_back(at);
                out.push(Cell { at, link });
            }
        }
    }
    out.sort_unstable();
    match cells.iter().filter(|c| left.has(**c)).min() {
        Some(bad) => Err(*bad),
        None => Ok(out),
    }
}

/// 还没通上路的格子，按包住它们的长方体逐格记，查和删都不用找。
struct Marks {
    low: [i32; 3],
    size: [i32; 3],
    on: Vec<bool>,
    count: usize,
}

impl Marks {
    fn new(cells: &[[i32; 3]]) -> Self {
        let edge = |i: usize, pick: fn(i32, i32) -> i32| cells.iter().map(|c| c[i]).reduce(pick);
        let low = std::array::from_fn(|i| edge(i, i32::min).unwrap_or(0));
        let size = std::array::from_fn(|i| edge(i, i32::max).map_or(0, |high| high - low[i] + 1));
        let mut out = Self {
            low,
            size,
            on: vec![false; size.iter().product::<i32>() as usize],
            count: 0,
        };
        for &c in cells {
            let at = out.index(c).expect("长方体包住每一格");
            out.count += usize::from(!std::mem::replace(&mut out.on[at], true));
        }
        out
    }

    fn index(&self, at: [i32; 3]) -> Option<usize> {
        let [x, y, z]: [i32; 3] = std::array::from_fn(|i| at[i] - self.low[i]);
        let [w, h, d] = self.size;
        let inside = (0..w).contains(&x) && (0..h).contains(&y) && (0..d).contains(&z);
        inside.then(|| ((y * d + z) * w + x) as usize)
    }

    fn has(&self, at: [i32; 3]) -> bool {
        self.index(at).is_some_and(|i| self.on[i])
    }

    fn take(&mut self, at: [i32; 3]) -> bool {
        let Some(i) = self.index(at).filter(|&i| self.on[i]) else {
            return false;
        };
        self.on[i] = false;
        self.count -= 1;
        true
    }
}
