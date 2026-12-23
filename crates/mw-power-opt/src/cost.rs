//! Minimum unit cable cost for fixed net terminal powers. In a residual
//! network the next unit costs +1 in the current direction, or -1 up to
//! cancellation in the other direction. This convex cost is exactly |flow|.
use crate::flow::{Arc, Network};
use crate::OptError;
use mw_power::{AllocInput, Allocation};
use std::collections::VecDeque;

pub(crate) fn route(i: &AllocInput, net: &Network, a: &Allocation) -> Result<Vec<i64>, OptError> {
    let mut balance = vec![0i128; i.spec.nodes];
    for (source, &out) in i.spec.sources.iter().zip(&a.source_out) {
        if out > 0 {
            balance[source.port.node] += i128::from(out)
        }
    }
    for (k, store) in i.spec.stores.iter().enumerate() {
        if let Some(v) = balance.get_mut(store.port.node) {
            *v += i128::from(a.store_out[k]) - i128::from(a.store_in[k]);
        }
    }
    for (l, r) in i.loads.iter().zip(&a.loads) {
        if r.granted > 0 {
            balance[l.port.node] -= i128::from(r.granted)
        }
    }
    let mut flow = vec![0i128; net.capacities.len()];
    let mut dist = vec![i64::MAX; balance.len()];
    let mut parent = vec![None; balance.len()];
    let mut queued = vec![false; balance.len()];
    let mut queue = VecDeque::new();
    while balance.iter().any(|v| *v > 0) {
        dist.fill(i64::MAX);
        parent.fill(None);
        for (k, &v) in balance.iter().enumerate() {
            if v > 0 {
                dist[k] = 0;
                queued[k] = true;
                queue.push_back(k)
            }
        }
        // Negative cancellation arcs require relaxing a vertex more than once.
        while let Some(u) = queue.pop_front() {
            queued[u] = false;
            for &arc in &net.adj[u] {
                let v = arc.to;
                let used = flow[arc.edge] * arc.sign;
                if used == net.limit(arc.edge, arc.sign) {
                    continue;
                }
                let cost = if used < 0 { -1 } else { 1 };
                if dist[u] + cost < dist[v] {
                    dist[v] = dist[u] + cost;
                    parent[v] = Some(Arc { to: u, ..arc });
                    if !queued[v] {
                        queue.push_back(v);
                        queued[v] = true
                    }
                }
            }
        }
        // Augment all still-valid shortest paths at this price before
        // another graph traversal. Shared prefixes may have filled or hit
        // the zero-flow kink, so recheck their price on every path.
        let price = (0..balance.len())
            .filter(|&v| balance[v] < 0 && dist[v] != i64::MAX)
            .map(|v| dist[v])
            .min()
            .ok_or(OptError::BadIndex)?;
        for sink in 0..balance.len() {
            if balance[sink] >= 0 || dist[sink] != price {
                continue;
            }
            let mut amount = -balance[sink];
            let mut u = sink;
            while let Some(edge) = parent[u] {
                let old = flow[edge.edge] * edge.sign;
                let cost = if old < 0 { -1 } else { 1 };
                if dist[edge.to] + cost != dist[u] {
                    amount = 0;
                    break;
                }
                amount = amount.min(if old < 0 {
                    -old
                } else {
                    net.limit(edge.edge, edge.sign) - old
                });
                u = edge.to;
            }
            if amount == 0 || balance[u] == 0 {
                continue;
            }
            amount = amount.min(balance[u]);
            balance[u] -= amount;
            balance[sink] += amount;
            u = sink;
            while let Some(edge) = parent[u] {
                flow[edge.edge] += edge.sign * amount;
                u = edge.to;
            }
        }
    }
    flow.into_iter()
        .map(|f| i64::try_from(f).map_err(|_| OptError::BadIndex))
        .collect()
}
