//! Distances and lexicographic parent selection are separate. No queue
//! entry copies its ancestors, even for a grid with many equal routes.
use crate::{graph::cost, Cell, Graph};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
struct Label {
    cell: Cell,
    time: u64,
    service: u64,
    parent: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Tree {
    index: HashMap<Cell, usize>,
    labels: Vec<Label>,
}

impl Tree {
    pub fn time(&self, to: Cell) -> Option<u64> {
        self.index.get(&to).map(|&k| self.labels[k].time)
    }
    pub fn path(&self, to: Cell) -> Option<Vec<Cell>> {
        let mut at = Some(*self.index.get(&to)?);
        let mut path = Vec::new();
        while let Some(k) = at {
            path.push(self.labels[k].cell);
            at = self.labels[k].parent;
        }
        path.reverse();
        Some(path)
    }
    pub fn reached(&self) -> impl Iterator<Item = Cell> + '_ {
        self.labels.iter().map(|l| l.cell)
    }
    fn insert(&mut self, cell: Cell, time: u64, service: u64) -> usize {
        let k = self.labels.len();
        self.index.insert(cell, k);
        self.labels.push(Label {
            cell,
            time,
            service,
            parent: None,
        });
        k
    }

    // All optimal incoming edges increase time strictly. Visiting this DAG
    // depth-first in coordinate order encounters the smallest prefix first.
    fn parents(&mut self, edges: &[Vec<usize>], goal: Option<Cell>) {
        let mut stack = vec![(0, None)];
        while let Some((k, previous)) = stack.pop() {
            if self.labels[k].parent.is_some() {
                continue;
            }
            self.labels[k].parent = previous;
            if goal == Some(self.labels[k].cell) {
                return;
            }
            for &j in edges[k].iter().rev() {
                let dest = self.labels[j];
                if self.labels[k].time.checked_add(dest.service) == Some(dest.time) {
                    stack.push((j, Some(k)));
                }
            }
        }
    }
}

pub fn search(g: &dyn Graph, from: Cell, packet: u32) -> Tree {
    explore(g, from, packet, None, 0, None)
}
pub fn route(g: &dyn Graph, from: Cell, to: Cell, packet: u32) -> Option<Vec<Cell>> {
    explore(g, from, packet, Some(to), 0, None).path(to)
}
/// Manhattan ordering first. Nonlocal edges are legal, so a final lower
/// bound check also covers graphs where min_ms overestimates the distance.
/// With [`Graph::local_min_ms`] the ordering itself is a lower bound, and the
/// search ends once nothing open can improve or tie the route.
pub fn route_astar(
    g: &dyn Graph,
    from: Cell,
    to: Cell,
    packet: u32,
    min_ms: u32,
) -> Option<Vec<Cell>> {
    explore(g, from, packet, Some(to), min_ms, None).path(to)
}

fn heuristic(c: Cell, to: Option<Cell>, min_ms: u32) -> u64 {
    let Some(goal) = to else { return 0 };
    c.iter()
        .zip(goal)
        .map(|(&a, b)| u64::from(a.abs_diff(b)))
        .sum::<u64>()
        .saturating_mul(min_ms.into())
}

/// `seen` collects every cell the search looked at, passable or not.
pub(crate) fn explore(
    g: &dyn Graph,
    from: Cell,
    packet: u32,
    goal: Option<Cell>,
    mut hint: u32,
    mut seen: Option<&mut HashSet<Cell>>,
) -> Tree {
    let local = g.local_min_ms();
    hint = hint.min(local.unwrap_or(hint));
    if let Some(seen) = &mut seen {
        seen.insert(from);
    }
    let mut tree = Tree::default();
    let Some(start) = cost(g, from, packet) else {
        return tree;
    };
    tree.insert(from, start, start);
    let mut edges = vec![Vec::new()];
    let mut queue = BinaryHeap::from([Reverse((start, start, 0usize))]);
    let mut neighbors = Vec::new();
    let mut upper = None;
    while let Some(Reverse((bound, time, k))) = queue.pop() {
        let current = tree.labels[k];
        if current.time != time {
            continue;
        }
        // With the promise `bound` never exceeds the time of a route through this
        // cell. Ties are still expanded, for the lexicographic choice.
        let reach = if local.is_some() && hint > 0 {
            bound.saturating_sub(1)
        } else {
            time
        };
        if upper.is_some_and(|end| reach >= end) {
            break;
        }
        if Some(current.cell) == goal {
            if hint == 0 {
                break;
            }
            if local.is_some() {
                upper = Some(time);
                continue;
            }
            // After finding a path use exact prefix cost to exclude every
            // open label that cannot improve it or tie it. No assumption
            // about adjacency, service bounds or axis alignment is needed.
            hint = 0;
            upper = Some(time);
            queue = queue
                .into_iter()
                .filter_map(|Reverse((_, t, j))| (t < time).then_some(Reverse((t, t, j))))
                .collect();
            continue;
        }
        neighbors.clear();
        g.neighbors(current.cell, &mut neighbors);
        neighbors.sort_unstable();
        neighbors.dedup();
        if let Some(seen) = &mut seen {
            seen.extend(neighbors.iter().copied());
        }
        edges[k].clear();
        for &next in &neighbors {
            let known = tree.index.get(&next).copied();
            let service = match known {
                Some(j) => tree.labels[j].service,
                None => match cost(g, next, packet) {
                    Some(v) => v,
                    None => continue,
                },
            };
            let Some(arrival) = time.checked_add(service) else {
                continue;
            };
            let j = if let Some(j) = known {
                if arrival > tree.labels[j].time {
                    continue;
                }
                if arrival == tree.labels[j].time {
                    edges[k].push(j);
                    continue;
                }
                tree.labels[j].time = arrival;
                j
            } else {
                edges.push(Vec::new());
                tree.insert(next, arrival, service)
            };
            edges[k].push(j);
            let priority = arrival.saturating_add(heuristic(next, goal, hint));
            queue.push(Reverse((priority, arrival, j)));
        }
    }
    tree.parents(&edges, goal);
    tree
}
