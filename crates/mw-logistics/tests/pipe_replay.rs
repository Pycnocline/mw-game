use mw_coord::Coord;
use mw_logistics::belt::Segment;
use mw_logistics::pipes::Pipes;
use mw_logistics::route::{FastestPath, Router, Topology};
use mw_logistics::store::Chest;
use mw_logistics::{Cell, Stack};
use std::collections::BTreeMap;

struct Rand(u32);

impl Rand {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) % n
    }
}

struct Graph {
    segments: BTreeMap<Cell, Segment>,
    edges: BTreeMap<Cell, Vec<Cell>>,
}

impl Topology for Graph {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>) {
        out.extend(&self.edges[&cell]);
    }
}

impl Graph {
    // Independent oracle for small cyclic graphs. Every shortest route is
    // simple because all traversable segments have strictly positive cost.
    fn enumerate(&self, path: &mut Vec<Cell>, to: Cell) -> Option<(u64, Vec<Cell>)> {
        let at = *path.last().unwrap();
        let segment = self.segments[&at];
        if segment.packet < 2 || segment.service_ms == 0 {
            return None;
        }
        if at == to {
            let total = path
                .iter()
                .map(|c| u64::from(self.segments[c].service_ms))
                .sum();
            return Some((total, path.clone()));
        }
        let mut best = None;
        for &next in &self.edges[&at] {
            if !path.contains(&next) {
                path.push(next);
                if let Some(candidate) = self.enumerate(path, to) {
                    if best.as_ref().is_none_or(|old| &candidate < old) {
                        best = Some(candidate);
                    }
                }
                path.pop();
            }
        }
        best
    }
}

#[test]
fn weighted_routes_match_exhaustive_search_on_directed_graphs() {
    let mut rng = Rand(42);
    let nodes: Vec<_> = (0..7).map(|x| [x, 0, 0]).collect();
    for _ in 0..256 {
        let mut graph = Graph {
            segments: BTreeMap::new(),
            edges: BTreeMap::new(),
        };
        for &c in &nodes {
            graph.segments.insert(
                c,
                Segment {
                    service_ms: rng.below(5),
                    packet: 1 + rng.below(4),
                },
            );
            graph.edges.insert(
                c,
                nodes
                    .iter()
                    .rev()
                    .filter(|_| rng.below(2) == 0)
                    .copied()
                    .collect(),
            );
        }
        let source = nodes[0];
        let target = nodes[6];
        let expected = graph.enumerate(&mut vec![source], target).map(|(_, p)| p);
        let router = FastestPath {
            segments: &graph.segments,
            packet: 2,
        };
        assert_eq!(router.route(&graph, source, target), expected);
    }
}

fn play(sliced: bool) -> Pipes {
    let mut rng = Rand(640);
    let mut intervals = Rand(942);
    let mut p = Pipes::default();
    for x in 0..5 {
        for y in 0..3 {
            p.install(
                [x, y, 0],
                Segment {
                    service_ms: 13 + rng.below(13),
                    packet: 2 + rng.below(4),
                },
            );
        }
    }
    let a = [0, 0, 0];
    let b = [0, 2, 0];
    let c = [4, 0, 0];
    let d = [4, 2, 0];
    for s in [a, b] {
        p.attach(s, Chest::new(1, 1000), None).unwrap();
        p.give(
            s,
            Stack {
                item: 7,
                count: 1000,
            },
        );
    }
    for r in [c, d] {
        p.attach(r, Chest::new(1, 1000), Some(1)).unwrap();
    }
    for _ in 0..450 {
        for at in [a, b] {
            let _ = p.send(at, 7, 1 + rng.below(5));
        }
        match rng.below(6) {
            0 => {
                let at = [1 + rng.below(3) as Coord, rng.below(3) as Coord, 0];
                let removed = p.remove(at).unwrap();
                p.restore(at, removed).unwrap();
            }
            1 => {
                let at = if rng.below(2) == 1 { c } else { d };
                let chest = p.detach(at).unwrap();
                p.attach(at, chest, Some(rng.below(2))).unwrap();
            }
            2 => {
                let at = [rng.below(5) as Coord, rng.below(3) as Coord, 0];
                p.recall(at);
            }
            _ => {}
        }
        let mut dt = u64::from(1 + rng.below(90));
        while dt > 0 {
            let step = if sliced {
                dt.min(1 + u64::from(intervals.below(12)))
            } else {
                dt
            };
            p.advance(step);
            let stored: u32 = [a, b, c, d]
                .iter()
                .map(|&x| p.chest(x).unwrap().total())
                .sum();
            let in_flight: u32 = p.packets().map(|(_, v)| v.stack.count).sum();
            assert_eq!(stored + in_flight, 2000);
            dt -= step;
        }
    }
    p
}

#[test]
fn game_time_slicing_preserves_routing_progress_and_rotation() {
    let direct = play(false);
    assert_eq!(direct, play(true));
}
