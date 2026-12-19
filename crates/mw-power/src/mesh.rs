//! Single-source cable networks. The cold solve proves every preferred path
//! fits. On a single loop, cutting one cable then fixes the entire circulation.

mod solve;

use crate::{Allocation, Grid, Link, LoadReq, PageExecutor, Power};
use std::sync::Arc;

impl Grid {
    pub(crate) fn mesh_dispatch(&self, loads: &[LoadReq]) -> Option<Allocation> {
        solve::solve(self, loads).map(|(allocation, _)| allocation)
    }

    /// Try an exact equal-demand allocation on a connected single-source cable
    /// network. A prefix may exhaust the source. If a path needs rerouting,
    /// return `None` and use normal dispatch. Only a single independent cycle
    /// yields a reusable [Ring], which may also have tree branches.
    pub fn allocate_mesh(&mut self, loads: &[LoadReq]) -> Option<(Allocation, Option<Ring>)> {
        let (allocation, parents) = solve::solve(self, loads)?;
        let links = &self.spec().links;
        let ring = if links.len() == parents.len() {
            Ring::new(links, &parents, &allocation.link_used)
        } else {
            None
        };
        if let Some(ring) = &ring {
            self.cycle = Some(Cycle {
                edges: ring.cycle.clone(),
                missing: None,
            });
        }
        Some((allocation, ring))
    }
}

// Grid caches only connectivity evidence. A cable-only, connected unicyclic
// graph stays connected after exactly one cycle edge disappears. Topology
// contains segment and terminal information only, never routes or edge IDs.
// The evidence survives a terminal move but never a network replacement.
#[derive(Clone, Debug)]
pub(crate) struct Cycle {
    edges: Option<Arc<[bool]>>,
    missing: Option<(usize, Link)>,
}

impl Cycle {
    pub(crate) fn open(&mut self, index: usize, link: Link) -> bool {
        if self.missing.is_some() || self.edges.as_ref().is_some_and(|mask| !mask[index]) {
            return false;
        }
        self.missing = Some((index, link));
        true
    }

    pub(crate) fn close(&mut self, index: usize, link: Link) -> bool {
        self.missing.take() == Some((index, link))
    }
}

/// Physical flows for one immutable set of granted loads and closed cables.
/// Discard on any change to grants, endpoints, ratings, capacities or order,
/// except for removing a single certified edge and restoring that exact edge.
pub struct Ring {
    // Clockwise signed flow. Branches have a fixed nonnegative magnitude.
    // Total draw is bounded by the sole source's rated port, well below i64::MAX.
    base: Vec<i64>,
    cycle: Option<Arc<[bool]>>,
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
            min_shift: low,
            max_shift: high,
        })
    }

    /// True if removing this closed-network edge keeps every grant valid.
    pub fn can_open(&self, index: usize) -> bool {
        self.base.get(index).is_some_and(|&shift| {
            (self.min_shift..=self.max_shift).contains(&shift)
                && self.cycle.as_ref().is_none_or(|mask| mask[index])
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
        let hole = cut.unwrap_or(self.base.len());
        let shift = cut.map_or(0, |i| self.base[i]);
        usage.resize(self.base.len() - usize::from(cut.is_some()), 0);
        pool.for_each(usage, size, |start, page| {
            let before = hole.saturating_sub(start).min(page.len());
            let (a, b) = page.split_at_mut(before);
            self.write_page(start, a, shift);
            if !b.is_empty() {
                self.write_page(start + before + 1, b, shift);
            }
        });
        Ok(())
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
