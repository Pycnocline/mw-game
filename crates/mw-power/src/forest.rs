//! Fully supplied cable trees have a unique flow, independent of load priority.

use crate::{Allocation, Grid, LinkKind, LoadReq, LoadResult, Power, TermStatus, Wait, MAX_TIER};

impl Grid {
    /// Try to grant every equal-power request on a forest of radial networks.
    /// Each tree may have at most one source. A shared port, unsupported topology,
    /// malformed request or any contention returns `None` for normal dispatch.
    pub fn allocate_radial(&self, loads: &[LoadReq]) -> Option<Allocation> {
        let spec = self.spec();
        let q = loads.first().map_or(1, |r| r.demand);
        if q == 0 || !spec.stores.is_empty() {
            return None;
        }
        let mut ports = Vec::with_capacity(loads.len() + spec.sources.len());
        for (i, source) in spec.sources.iter().enumerate() {
            let port = source.port;
            if self.topology().source_status[i] != TermStatus::Ok
                || port.tier > MAX_TIER
                || port.width == 0
            {
                return None;
            }
            ports.push((port.node, port.seq));
        }
        let mut demand = vec![0_u64; spec.nodes];
        for (i, req) in loads.iter().enumerate() {
            if req.id != i
                || req.demand != q
                || req.port.tier > MAX_TIER
                || req.port.capacity() < q
                || self.topology().load_status(req) != TermStatus::Ok
            {
                return None;
            }
            ports.push((req.port.node, req.port.seq));
            let total = &mut demand[req.port.node];
            *total = total.checked_add(q)?;
        }
        ports.sort_unstable();
        if ports.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }

        let link_used = self.radial_flows(&mut demand)?;
        let mut source_out = Vec::with_capacity(spec.sources.len());
        for (i, source) in spec.sources.iter().enumerate() {
            let needed = demand[source.port.node];
            let available = self
                .source_available(i)
                .min(source.max_output)
                .min(source.port.capacity());
            if needed > available {
                return None;
            }
            source_out.push(needed);
        }
        Some(Allocation {
            loads: (0..loads.len())
                .map(|id| LoadResult {
                    id,
                    granted: q,
                    wait: Wait::None,
                })
                .collect(),
            link_used,
            source_out,
            ..Default::default()
        })
    }

    fn radial_flows(&self, demand: &mut [Power]) -> Option<Vec<Power>> {
        let spec = self.spec();
        let mut adj = vec![Vec::new(); spec.nodes];
        for (i, link) in spec.links.iter().enumerate() {
            if !matches!(link.kind, LinkKind::Cable { rated_tier } if rated_tier <= MAX_TIER)
                || !self.topology().link_usable(link)
            {
                return None;
            }
            adj[link.a].push((link.b, i));
            adj[link.b].push((link.a, i));
        }
        // Visit all sources first. A second visit implies a cycle or two sources
        // in one component. Check even unpowered islands for cycles.
        let mut stack: Vec<_> = spec.sources.iter().map(|s| (s.port.node, None)).collect();
        let mut seen = vec![false; spec.nodes];
        let mut islands = 0..spec.nodes;
        let mut branches = Vec::with_capacity(spec.links.len());
        while let Some((node, via)) = stack
            .pop()
            .or_else(|| islands.find(|&n| !seen[n]).map(|n| (n, None)))
        {
            if seen[node] {
                return None;
            }
            seen[node] = true;
            for &(child, edge) in &adj[node] {
                if Some(edge) != via {
                    branches.push((child, node, edge));
                    stack.push((child, Some(edge)));
                }
            }
        }

        let mut used = vec![0; spec.links.len()];
        for (child, parent, edge) in branches.into_iter().rev() {
            let flow = demand[child];
            if flow > spec.links[edge].capacity {
                return None;
            }
            used[edge] = flow;
            demand[parent] = demand[parent].checked_add(flow)?;
        }
        Some(used)
    }
}
