//! 炸药扎堆时合并成更强的一股：每个炸药的强度取决于它周围有多少个一起起爆的。

use crate::Pos;
use mw_runtime::{delta, shift};
use std::collections::BTreeMap;

/// 往每个方向数几格。
const REACH: i32 = 4;
/// 一个区块加上四周余量的边长，多留一层放前缀和的零边。
const SIDE: usize = (16 + 2 * REACH + 1) as usize;

/// `n` 个炸药扎堆时单个的起始强度：随个数的立方根增长，体积大致与个数成正比。
pub(crate) fn strength(n: u32) -> u16 {
    // 立方根放大一百倍取整，不用浮点，各平台结果相同。
    let target = u64::from(n.max(1)) * 1_000_000;
    let mut root = 100u64;
    while (root + 1).pow(3) <= target {
        root += 1;
    }
    (28 + 42 * root / 100) as u16
}

/// `sites` 须升序无重复。返回各炸药以自己为中心 9×9×9 范围内的炸药数（含自己）。
pub(crate) fn neighbours(sites: &[Pos]) -> Vec<u32> {
    let mut tiles: BTreeMap<Pos, Vec<usize>> = BTreeMap::new();
    for (i, p) in sites.iter().enumerate() {
        tiles.entry(p.map(|v| v >> 4)).or_default().push(i);
    }
    let mut out = vec![0; sites.len()];
    let mut near = Vec::new();
    for (tile, own) in &tiles {
        near.clear();
        for i in 0..27 {
            let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            let t = shift(*tile, d);
            near.extend(tiles.get(&t).into_iter().flatten().map(|&i| sites[i]));
        }
        // 稀稀落落时两两比较更省，扎堆时用三维前缀和。
        if own.len() * near.len() <= SIDE.pow(3) {
            for &i in own {
                let inside = |q: &&Pos| {
                    (0..3).all(|a| delta(q[a], sites[i][a]).unsigned_abs() <= REACH.unsigned_abs())
                };
                out[i] = near.iter().filter(inside).count() as u32;
            }
        } else {
            let sums = prefix(tile, &near);
            for &i in own {
                out[i] = window(&sums, tile, sites[i]);
            }
        }
    }
    out
}

fn at(x: usize, y: usize, z: usize) -> usize {
    (y * SIDE + z) * SIDE + x
}

/// 区块外扩四格范围的三维前缀和。
fn prefix(tile: &Pos, near: &[Pos]) -> Vec<u32> {
    let mut s = vec![0u32; SIDE.pow(3)];
    for q in near {
        let l = [0, 1, 2].map(|a| delta(q[a], tile[a] * 16) + REACH + 1);
        if l.iter().all(|&v| (1..SIDE as i32).contains(&v)) {
            let [x, y, z] = l.map(|v| v as usize);
            s[at(x, y, z)] += 1;
        }
    }
    for y in 1..SIDE {
        for z in 1..SIDE {
            for x in 1..SIDE {
                s[at(x, y, z)] += s[at(x - 1, y, z)];
            }
        }
    }
    for y in 1..SIDE {
        for z in 1..SIDE {
            for x in 1..SIDE {
                s[at(x, y, z)] += s[at(x, y, z - 1)];
            }
        }
    }
    for y in 1..SIDE {
        for z in 1..SIDE {
            for x in 1..SIDE {
                s[at(x, y, z)] += s[at(x, y - 1, z)];
            }
        }
    }
    s
}

fn window(s: &[u32], tile: &Pos, p: Pos) -> u32 {
    let lo = [0, 1, 2].map(|a| delta(p[a], tile[a] * 16) as usize);
    let hi = lo.map(|v| v + 2 * REACH as usize + 1);
    let g = |x: usize, y: usize, z: usize| i64::from(s[at(x, y, z)]);
    let (a, b) = (lo, hi);
    (g(b[0], b[1], b[2]) - g(a[0], b[1], b[2]) - g(b[0], a[1], b[2]) - g(b[0], b[1], a[2])
        + g(a[0], a[1], b[2])
        + g(a[0], b[1], a[2])
        + g(b[0], a[1], a[2])
        - g(a[0], a[1], a[2])) as u32
}
