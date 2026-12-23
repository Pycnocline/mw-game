//! 寻路、路线缓存和成环枚举的耗时。每项先核对结果相同，再各取几次的中位数。
//!
//! `cargo run --release --locked -p mw-mod-automation --example route_bench`
use mw_pathfind::{route, route_astar, search, Cell, Graph, RouteCache, TunnelGraph};
use mw_runtime::Coord;
use std::cell::Cell as Count;
use std::collections::HashMap;
use std::time::Instant;

/// 每格快慢不同的方形管网，中间有几堵留口的墙。
struct Grid {
    cells: HashMap<Cell, u32>,
    version: u64,
    promise: Option<u32>,
    visited: Count<usize>,
}

fn mix(v: u64) -> u64 {
    v.wrapping_add(42)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .rotate_left(23)
}

impl Grid {
    fn new(side: Coord) -> Self {
        let mut cells = HashMap::new();
        for x in 0..side {
            for y in 0..side {
                if x % 40 != 20 || y % 50 == 7 {
                    let kind = mix(mix(x as u64) ^ y as u64) % 5;
                    cells.insert([x, y, 0], 400 + 50 * kind as u32);
                }
            }
        }
        Self {
            cells,
            version: 0,
            promise: Some(400),
            visited: Count::new(0),
        }
    }
}

impl Graph for Grid {
    fn neighbors(&self, [x, y, z]: Cell, out: &mut Vec<Cell>) {
        self.visited.set(self.visited.get() + 1);
        let around = [[x - 1, y, z], [x + 1, y, z], [x, y - 1, z], [x, y + 1, z]];
        out.extend(around.into_iter().filter(|c| self.cells.contains_key(c)));
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        self.cells.get(&c).copied()
    }
    fn local_min_ms(&self) -> Option<u32> {
        self.promise
    }
    fn version(&self) -> u64 {
        self.version
    }
}

fn median(rounds: usize, mut run: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = (0..rounds)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[rounds / 2]
}

fn routes(side: Coord) {
    let mut g = Grid::new(side);
    let far = side - 2;
    for (name, from, to) in [
        (
            "近",
            [side / 2, side / 2, 0],
            [side / 2 + 12, side / 2 + 9, 0],
        ),
        ("远", [1, 1, 0], [far, far, 0]),
    ] {
        assert!(g.cells.contains_key(&from) && g.cells.contains_key(&to));
        let expected = search(&g, from, 4).path(to);
        let mut line = format!("{} 格 {name}：", g.cells.len());
        for (label, promise, hint) in [
            ("无提示", None, 0),
            ("旧提示", None, 400),
            ("提前停", Some(400), 400),
        ] {
            g.promise = promise;
            assert_eq!(route_astar(&g, from, to, 4, hint), expected);
            g.visited.set(0);
            let ms = median(7, || drop(route_astar(&g, from, to, 4, hint)));
            line += &format!(" {label} {ms:.3} ms/{} 格", g.visited.get() / 7);
        }
        println!("{line}");
    }
}

/// 64 条各在一角的路线，每次改一格后全部再问一遍。
fn cache(side: Coord) {
    let mut g = Grid::new(side);
    let ask: Vec<(Cell, Cell)> = (0..64)
        .map(|k| {
            let at = |v: u64| 40 * ((mix(v) % (side as u64 / 40)) as Coord) + 2;
            let from = [at(k), at(k + 100), 0];
            (from, [from[0] + 14, from[1] + 11, 0])
        })
        .collect();
    let (mut trees, mut kept) = (RouteCache::new(64), RouteCache::new(64));
    for &(a, b) in &ask {
        trees.tree(&g, a, 4);
        kept.route(&g, a, b, 4);
    }
    let mut step = 0;
    let mut edit = |g: &mut Grid| {
        step += 1;
        let at = [
            (mix(step) % side as u64) as Coord,
            (mix(step + 900) % side as u64) as Coord,
            0,
        ];
        let ms = 400 + 50 * (mix(step + 77) % 5) as u32;
        g.cells.insert(at, ms);
        g.version += 1;
        at
    };
    let mut by_tree = Vec::new();
    let tree_ms = median(3, || {
        let at = edit(&mut g);
        trees.invalidate(&[at]);
        kept.invalidate(&[at]);
        by_tree = ask
            .iter()
            .map(|&(a, b)| trees.tree(&g, a, 4).path(b))
            .collect();
    });
    let by_route: Vec<_> = ask.iter().map(|&(a, b)| kept.route(&g, a, b, 4)).collect();
    assert_eq!(by_tree, by_route);
    let route_ms = median(101, || {
        let at = edit(&mut g);
        kept.invalidate(&[at]);
        for &(a, b) in &ask {
            kept.route(&g, a, b, 4);
        }
    });
    for &(a, b) in &ask {
        assert_eq!(kept.route(&g, a, b, 4), route(&g, a, b, 4));
    }
    println!(
        "{} 格，改一格后问 64 条路线：整棵树缓存 {tree_ms:.3} ms，按块失效的路线缓存 {route_ms:.4} ms",
        g.cells.len()
    );
}

/// 前段 `arms` 层菱形进入后段 `arms` 层菱形，后段自成环。
fn cycles(arms: u32) {
    let mut g = TunnelGraph::new();
    let nodes = 6 * arms + 2;
    for v in 0..nodes {
        g.add_node(v);
    }
    let diamond = |g: &mut TunnelGraph, from: u32| {
        for mid in [from + 1, from + 2] {
            g.restore_edge(from, mid).unwrap();
            g.restore_edge(mid, from + 3).unwrap();
        }
    };
    for k in 0..2 * arms {
        diamond(&mut g, 3 * k);
    }
    // 后段的尾回到后段的头，再从头回到 0，两段都可达但只有少数路能闭合。
    let (head, tail) = (3 * arms, 6 * arms);
    g.restore_edge(tail, head).unwrap();
    g.restore_edge(head, 0).unwrap();
    let mut found = 0;
    let ms = median(3, || found = g.find_cycles().len());
    println!("成环枚举 {nodes} 点：{found} 个环，{ms:.3} ms");
}

fn main() {
    for side in [32, 100, 317] {
        routes(side);
    }
    for side in [100, 317] {
        cache(side);
    }
    for arms in [6, 8, 10] {
        cycles(arms);
    }
}
