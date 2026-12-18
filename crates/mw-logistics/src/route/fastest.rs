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
        self.search(topo, from).path(to)
    }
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
}

impl FastestPath<'_> {
    pub(crate) fn search(&self, topo: &dyn Topology, from: Cell) -> Routes {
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
            neighbors.clear();
            topo.neighbors(at, &mut neighbors);
            neighbors.sort_unstable();
            for &next in &neighbors {
                let Some(arrival) = cost(next).and_then(|ms| time.checked_add(ms)) else {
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
