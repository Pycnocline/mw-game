//! Shortest-path search and flow movement over usable links.

use crate::types::Power;
use std::collections::VecDeque;

#[derive(Clone)]
pub struct Left {
    pub link: Vec<Power>,
    pub source: Vec<Power>,
    pub store: Vec<Power>,
}

pub type Adj = Vec<Vec<(usize, usize)>>;

fn shortest(
    adj: &Adj,
    left: &[Power],
    from: usize,
    to: usize,
    respect: bool,
) -> Option<Vec<usize>> {
    let mut prev: Vec<Option<(usize, usize)>> = vec![None; adj.len()];
    let mut seen = vec![false; adj.len()];
    let mut queue = VecDeque::from([from]);
    seen[from] = true;
    while let Some(n) = queue.pop_front() {
        if n == to {
            break;
        }
        for &(edge, other) in &adj[n] {
            if !seen[other] && (!respect || left[edge] > 0) {
                seen[other] = true;
                prev[other] = Some((n, edge));
                queue.push_back(other);
            }
        }
    }
    if !seen[to] {
        return None;
    }
    let mut path = Vec::new();
    let mut at = to;
    while let Some((p, e)) = prev[at] {
        path.push(e);
        at = p;
    }
    path.reverse();
    Some(path)
}

/// Move up to `cap` along the path; returns what moved and the link that limited it.
pub fn push(
    adj: &Adj,
    left: &mut Left,
    from: usize,
    to: usize,
    cap: Power,
) -> (Power, Option<usize>) {
    let Some(path) = shortest(adj, &left.link, from, to, true) else {
        let blocked = shortest(adj, &left.link, from, to, false)
            .and_then(|p| p.into_iter().find(|&e| left.link[e] == 0));
        return (0, blocked);
    };
    let room = path
        .iter()
        .map(|&e| left.link[e])
        .min()
        .unwrap_or(Power::MAX);
    let moved = room.min(cap);
    let limit = path
        .iter()
        .copied()
        .find(|&e| left.link[e] == room)
        .filter(|_| room < cap);
    for e in path {
        left.link[e] -= moved;
    }
    (moved, limit)
}
