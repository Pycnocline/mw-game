//! Route finding and channel sharing behind swappable traits.

mod fastest;
#[cfg(test)]
pub(crate) use fastest::expanded;
pub use fastest::FastestPath;
pub(crate) use fastest::Routes;

use crate::Cell;
use std::collections::{HashMap, VecDeque};

/// What the world exposes: which cells a pipe or belt connects to.
pub trait Topology {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>);
}

/// Picks a path of cells from `from` to `to`, both included.
pub trait Router {
    fn route(&self, topo: &dyn Topology, from: Cell, to: Cell) -> Option<Vec<Cell>>;
}

/// Shortest path by hop count. Equal paths break ties by smaller coordinates.
#[derive(Default)]
pub struct ShortestPath;

impl Router for ShortestPath {
    fn route(&self, topo: &dyn Topology, from: Cell, to: Cell) -> Option<Vec<Cell>> {
        let mut prev: HashMap<Cell, Cell> = HashMap::new();
        let mut queue = VecDeque::from([from]);
        let mut buf = Vec::new();
        while let Some(c) = queue.pop_front() {
            if c == to {
                let mut path = vec![c];
                let mut at = c;
                while at != from {
                    at = prev[&at];
                    path.push(at);
                }
                path.reverse();
                return Some(path);
            }
            buf.clear();
            topo.neighbors(c, &mut buf);
            buf.sort_unstable();
            for &n in &buf {
                if n != from && !prev.contains_key(&n) {
                    prev.insert(n, c);
                    queue.push_back(n);
                }
            }
        }
        None
    }
}

/// Decides which of several competing requesters uses a shared channel now.
pub trait Arbiter {
    /// `ready` is sorted ascending by requester id and not empty.
    fn pick(&mut self, ready: &[u32]) -> u32;
}

/// Round robin that remembers the last winner. Saved with the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoundRobin {
    pub last: Option<u32>,
}

impl Arbiter for RoundRobin {
    fn pick(&mut self, ready: &[u32]) -> u32 {
        let win = match self.last {
            Some(l) => ready.iter().copied().find(|&r| r > l).unwrap_or(ready[0]),
            None => ready[0],
        };
        self.last = Some(win);
        win
    }
}
