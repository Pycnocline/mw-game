//! Integer service times. One search covers every candidate destination.

use super::{Router, Topology};
use crate::{belt::Segment, Cell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// Only installed, positive-duration segments that fit the packet are passable.
/// Both endpoints consume service time. Equal costs prefer the first path in
/// lexicographic cell order, independent of neighbor enumeration order.
pub struct FastestPath<'a> {
    pub segments: &'a BTreeMap<Cell, Segment>,
    pub packet: u32,
}

impl Router for FastestPath<'_> {
    fn route(&self, topo: &dyn Topology, from: Cell, to: Cell) -> Option<Vec<Cell>> {
        self.search_until(topo, from, Some(to), u64::MAX).path(to)
    }
}

#[cfg(test)]
thread_local!(static EXPANDED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// Cells expanded by all searches of this thread, to test the work done.
#[cfg(test)]
pub(crate) fn expanded() -> usize {
    EXPANDED.with(std::cell::Cell::get)
}

#[derive(Clone, Copy)]
struct Label {
    time: u64,
    parent: Option<Cell>,
}

#[derive(Default)]
pub(crate) struct Routes(BTreeMap<Cell, Label>);

impl Routes {
    pub fn time(&self, to: Cell) -> Option<u64> {
        self.0.get(&to).map(|label| label.time)
    }

    pub fn path(&self, mut to: Cell) -> Option<Vec<Cell>> {
        let mut path = vec![to];
        while let Some(parent) = self.0.get(&to)?.parent {
            path.push(parent);
            to = parent;
        }
        path.reverse();
        Some(path)
    }

    /// The way from `at` to the start of this search, start first and without
    /// `at`. Times count both ends and edges run both ways, so stepping to the
    /// lowest cell that is nearer by exactly this cell's own time gives the way a
    /// search from `at` would choose.
    pub fn way_back(&self, topo: &dyn Topology, mut at: Cell) -> Option<Vec<Cell>> {
        self.time(at)?;
        let mut path = Vec::new();
        let mut neighbors = Vec::new();
        // The start has no parent. Every other label got one.
        while let Some(parent) = self.0[&at].parent {
            let before = self.time(parent)?;
            neighbors.clear();
            topo.neighbors(at, &mut neighbors);
            let equal = neighbors.iter().filter(|&&n| self.time(n) == Some(before));
            at = *equal.min()?;
            path.push(at);
        }
        path.reverse();
        Some(path)
    }
}

impl FastestPath<'_> {
    /// Labels from `from`, without looking further than needed: up to the time of
    /// `goal`, and never beyond `limit`. With a goal, only the goal and cells
    /// nearer than it are sure to be right.
    pub(crate) fn search_until(
        &self,
        topo: &dyn Topology,
        from: Cell,
        goal: Option<Cell>,
        limit: u64,
    ) -> Routes {
        let cost = |c: Cell| {
            self.segments
                .get(&c)
                .filter(|s| s.service_ms > 0 && s.packet >= self.packet.max(1))
                .map(|s| u64::from(s.service_ms))
        };
        let mut routes = Routes::default();
        let Some(start) = cost(from) else {
            return routes;
        };
        routes.0.insert(
            from,
            Label {
                time: start,
                parent: None,
            },
        );
        let mut queue = BinaryHeap::from([Reverse((start, from))]);
        let mut neighbors = Vec::new();
        let mut onward = BTreeMap::<Cell, Vec<Cell>>::new();
        while let Some(Reverse((time, at))) = queue.pop() {
            // Every tied way into the goal comes from an earlier cell.
            if goal.and_then(|g| routes.time(g)).is_some_and(|t| time >= t) {
                break;
            }
            #[cfg(test)]
            EXPANDED.with(|n| n.set(n.get() + 1));
            neighbors.clear();
            topo.neighbors(at, &mut neighbors);
            neighbors.sort_unstable();
            for &next in &neighbors {
                let Some(arrival) = cost(next)
                    .and_then(|ms| time.checked_add(ms))
                    .filter(|&t| t <= limit)
                else {
                    continue;
                };
                // Every edge entering a cell adds the same positive cost.
                // First discovery already has minimum time. Retain all tied
                // edges without repeatedly copying entire paths on a grid.
                if let std::collections::btree_map::Entry::Vacant(slot) = routes.0.entry(next) {
                    slot.insert(Label {
                        time: arrival,
                        parent: None,
                    });
                    queue.push(Reverse((arrival, next)));
                }
                if routes.time(next) == Some(arrival) {
                    onward.entry(at).or_default().push(next);
                }
            }
        }
        // Times strictly increase along these edges. The first depth-first
        // visit in coordinate order gives the lexicographically first route.
        let mut stack = vec![(from, None)];
        while let Some((cell, parent)) = stack.pop() {
            let label = routes.0.get_mut(&cell).unwrap();
            if label.parent.is_some() {
                continue;
            }
            label.parent = parent;
            if let Some(children) = onward.remove(&cell) {
                stack.extend(children.into_iter().rev().map(|next| (next, Some(cell))));
            }
        }
        routes
    }
}
