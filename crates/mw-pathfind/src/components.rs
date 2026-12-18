use crate::{graph::cost, Cell, Graph};
use std::collections::{BTreeMap, BTreeSet, HashSet};

fn root(parents: &mut [usize], mut v: usize) -> usize {
    while parents[v] != v {
        parents[v] = parents[parents[v]];
        v = parents[v];
    }
    v
}

/// Weak components of the passable induced graph. Number components in
/// order of their smallest cell, independent of input and edge order.
pub fn components(g: &dyn Graph, cells: &[Cell]) -> Vec<(Cell, u32)> {
    let ordered: BTreeSet<_> = cells
        .iter()
        .copied()
        .filter(|&c| cost(g, c, 1).is_some())
        .collect();
    let indices: BTreeMap<_, _> = ordered
        .into_iter()
        .enumerate()
        .map(|(i, c)| (c, i))
        .collect();
    let mut parents: Vec<_> = (0..indices.len()).collect();
    let mut neighbors = Vec::new();
    for (&c, &i) in &indices {
        neighbors.clear();
        g.neighbors(c, &mut neighbors);
        for other in &neighbors {
            if let Some(&j) = indices.get(other) {
                let a = root(&mut parents, i);
                let b = root(&mut parents, j);
                parents[a.max(b)] = a.min(b);
            }
        }
    }
    let mut ids = BTreeMap::new();
    indices
        .into_iter()
        .map(|(c, i)| {
            let n = ids.len() as u32;
            (c, *ids.entry(root(&mut parents, i)).or_insert(n))
        })
        .collect()
}

/// Reachable component ignoring packet width plus its impassable frontier.
/// Including the frontier also catches a newly opened filter or direction.
pub(crate) fn footprint(g: &dyn Graph, start: Cell) -> (Cell, HashSet<Cell>) {
    let mut key = start;
    let mut seen = HashSet::from([start]);
    let mut stack = vec![start];
    let mut neighbors = Vec::new();
    while let Some(at) = stack.pop() {
        if cost(g, at, 1).is_none() {
            continue;
        }
        key = key.min(at);
        neighbors.clear();
        g.neighbors(at, &mut neighbors);
        for &v in &neighbors {
            if seen.insert(v) {
                stack.push(v)
            }
        }
    }
    (key, seen)
}
