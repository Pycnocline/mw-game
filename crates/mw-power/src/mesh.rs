//! Certified cable networks. The cold solve proves every preferred path
//! fits. On a single loop, cutting one cable then fixes the entire circulation.

mod cycle;
pub(crate) use cycle::Cycle;
mod multi;
mod solve;

use crate::{Allocation, Grid, Link, LoadReq, PageExecutor, Power};
use std::sync::Arc;

impl Grid {
    pub(crate) fn greedy_line(&self, loads: &[LoadReq]) -> Option<Allocation> {
        multi::greedy(self, loads)
    }

    pub(crate) fn mesh_dispatch(&self, loads: &[LoadReq]) -> Option<Allocation> {
        if self.use_line_solver() {
            return multi::solve(self, loads).map(|(allocation, _)| allocation);
        }
        solve::solve(self, loads).map(|(allocation, _)| allocation)
    }

    fn use_line_solver(&self) -> bool {
        let spec = self.spec();
        spec.sources.len() > 1 || spec.links.len() < spec.nodes.saturating_sub(1)
    }

    /// Try an exact equal-demand allocation on a single-source cable
    /// mesh or a multi-source ring/path. If a path needs rerouting,
    /// return `None` and use normal dispatch. Only a single independent cycle
    /// yields a reusable [Ring], which may also have tree branches.
    pub fn allocate_mesh(&mut self, loads: &[LoadReq]) -> Option<(Allocation, Option<Ring>)> {
        let (allocation, ring) = if self.use_line_solver() {
            multi::solve(self, loads)?
        } else {
            let (allocation, parents) = solve::solve(self, loads)?;
            let links = &self.spec().links;
            let ring = if links.len() == parents.len() {
                Ring::new(links, &parents, &allocation.link_used)
            } else {
                None
            };
            (allocation, ring)
        };
        if let Some(ring) = &ring {
            self.cycle = Some(Cycle::new(self.spec(), loads, ring.cycle.clone()));
        }
        Some((allocation, ring))
    }
}

/// Physical flows for one immutable set of granted loads and closed cables.
/// Discard on any change to grants, endpoints, ratings, capacities or order,
/// except for removing a single certified edge and restoring that exact edge.
pub struct Ring {
    // Clockwise signed flow. Branches have a fixed nonnegative magnitude.
    // Each solver checks the total demand or bounds it by a single rated port.
    base: Vec<i64>,
    cycle: Option<Arc<[bool]>>,
    safe_cut: Option<Vec<bool>>,
    min_shift: i64,
    max_shift: i64,
}

impl Ring {
    fn new(links: &[Link], parents: &[(usize, usize)], used: &[Power]) -> Option<Self> {
        // The closed network has exactly one non-tree edge. Orient it a -> b.
        // Walk b -> root -> a. Common segments cancel above the common ancestor.
        let (extra, link) = links
            .iter()
            .enumerate()
            .find(|(i, link)| parents[link.a].1 != *i && parents[link.b].1 != *i)?;
        let mut sign = vec![0_i8; links.len()];
        sign[extra] = 1;
        for (mut at, direction) in [(link.a, 1), (link.b, -1)] {
            while parents[at].1 != usize::MAX {
                let (prev, edge) = parents[at];
                sign[edge] += direction;
                at = prev;
            }
        }
        let mut base = Vec::with_capacity(links.len());
        let (mut low, mut high) = (i64::MIN, i64::MAX);
        for ((&direction, &flow), link) in sign.iter().zip(used).zip(links) {
            let magnitude = i64::try_from(flow).ok()?;
            let signed = if direction < 0 { -magnitude } else { magnitude };
            base.push(signed);
            if direction != 0 {
                // Every remaining cable must satisfy |flow - shift| <= capacity.
                // The removed edge itself always has zero shifted flow.
                let capacity = i64::try_from(link.capacity).unwrap_or(i64::MAX);
                low = low.max(signed.saturating_sub(capacity));
                high = high.min(signed.saturating_add(capacity));
            }
        }
        let cycle = sign
            .contains(&0)
            .then(|| sign.into_iter().map(|s| s != 0).collect());
        Some(Self {
            base,
            cycle,
            safe_cut: None,
            min_shift: low,
            max_shift: high,
        })
    }

    fn multi(base: Vec<i64>, gross: Vec<Power>, links: &[Link]) -> Self {
        // At ANY priority prefix the signed flow on edge i lies in
        // [-reverse[i], forward[i]]. Opening k subtracts the current flow
        // of k everywhere. Bound both directions before reusing the grants.
        let bounds = || {
            base.iter().zip(&gross).map(|(&net, &amount)| {
                let forward = ((i128::from(amount) + i128::from(net)) / 2) as u64;
                (forward, amount - forward)
            })
        };
        let mut room = (Power::MAX, Power::MAX);
        for ((forward, reverse), edge) in bounds().zip(links) {
            room.0 = room.0.min(edge.capacity - forward);
            room.1 = room.1.min(edge.capacity - reverse);
        }
        let safe = bounds().map(|(f, r)| r <= room.0 && f <= room.1).collect();
        Self {
            base,
            cycle: None,
            safe_cut: Some(safe),
            min_shift: i64::MIN,
            max_shift: i64::MAX,
        }
    }

    /// True if removing this closed-network edge keeps every grant valid.
    pub fn can_open(&self, index: usize) -> bool {
        self.base.get(index).is_some_and(|&shift| {
            (self.min_shift..=self.max_shift).contains(&shift)
                && self.cycle.as_ref().is_none_or(|mask| mask[index])
                && self.safe_cut.as_ref().is_none_or(|mask| mask[index])
        })
    }

    /// Publish exact cable magnitudes in the current dense link order.
    /// Pass the missing edge's original index, or `None` for the closed ring.
    /// This updates only the electrical report. No machine is stepped here.
    pub fn write_usage(
        &self,
        cut: Option<usize>,
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        if size == 0 || cut.is_some_and(|i| !self.can_open(i)) {
            return Err("invalid ring cut or page size");
        }
        let holes = cut.map_or([self.base.len(); 2], |i| [i, self.base.len()]);
        self.publish(holes, usage, pool, size);
        Ok(())
    }

    /// Both edges of an unoccupied through-cable carry the same signed flow.
    pub fn can_unplug(&self, [a, b]: [usize; 2]) -> bool {
        a < b && self.can_open(a) && self.can_open(b) && self.base[a] == self.base[b]
    }

    /// Publish the surviving links after removing a complete through-cable.
    pub fn write_unplugged(
        &self,
        edges: [usize; 2],
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) -> Result<(), &'static str> {
        if !self.can_unplug(edges) || size == 0 {
            return Err("invalid through-cable or page size");
        }
        self.publish(edges, usage, pool, size);
        Ok(())
    }

    fn publish(
        &self,
        holes: [usize; 2],
        usage: &mut Vec<Power>,
        pool: &impl PageExecutor,
        size: usize,
    ) {
        let shift = self.base.get(holes[0]).copied().unwrap_or(0);
        let count = holes.iter().filter(|&&i| i < self.base.len()).count();
        usage.resize(self.base.len() - count, 0);
        pool.for_each(usage, size, |start, page| {
            let (mut src, mut rest) = (start, page);
            for &hole in &holes[..count] {
                let before = hole.saturating_sub(src).min(rest.len());
                let (first, tail) = rest.split_at_mut(before);
                self.write_page(src, first, shift);
                if tail.is_empty() {
                    return;
                }
                src += before + 1;
                rest = tail;
            }
            self.write_page(src, rest, shift);
        });
    }

    fn write_page(&self, start: usize, out: &mut [Power], shift: i64) {
        let source = &self.base[start..start + out.len()];
        if let Some(mask) = &self.cycle {
            for ((slot, &flow), &on_ring) in out.iter_mut().zip(source).zip(&mask[start..]) {
                *slot = flow.abs_diff(if on_ring { shift } else { 0 });
            }
        } else {
            for (slot, &flow) in out.iter_mut().zip(source) {
                *slot = flow.abs_diff(shift);
            }
        }
    }
}
