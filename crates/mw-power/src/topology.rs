//! Topology layer: segments by tier and a status for every terminal.

use crate::types::*;

#[derive(Clone, Debug)]
pub struct Topology {
    pub segment_of: Vec<usize>,
    pub segment_tier: Vec<Option<u8>>,
    pub source_status: Vec<TermStatus>,
    pub store_status: Vec<TermStatus>,
    /// Whether any link is one-way. Solvers that treat links as two-way must stand aside.
    pub directed: bool,
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

pub fn build_topology(spec: &GridSpec) -> Topology {
    let mut parent: Vec<usize> = (0..spec.nodes).collect();
    for link in &spec.links {
        if matches!(link.kind, LinkKind::Cable { .. }) {
            let (ra, rb) = (find(&mut parent, link.a), find(&mut parent, link.b));
            let (lo, hi) = (ra.min(rb), ra.max(rb));
            parent[hi] = lo;
        }
    }
    let segment_of: Vec<usize> = (0..spec.nodes).map(|n| find(&mut parent, n)).collect();
    let mut segment_tier = vec![None; spec.nodes];
    // Earliest attachment fixes a segment's tier; later terminals of another tier conflict.
    let mut terms: Vec<(u32, bool, usize, Port)> = Vec::new();
    terms.extend(
        spec.sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.port.seq, true, i, s.port)),
    );
    // A store that can hold nothing is only where a device hangs on the grid, so it
    // neither fixes a segment's tier nor conflicts with it.
    terms.extend(
        spec.stores
            .iter()
            .enumerate()
            .filter(|(_, s)| s.capacity > 0)
            .map(|(i, s)| (s.port.seq, false, i, s.port)),
    );
    terms.sort_by_key(|t| (t.0, !t.1, t.2));
    let mut source_status = vec![TermStatus::Ok; spec.sources.len()];
    // Zero-capacity stores take no part in dispatch: they have nothing to give or take.
    let mut store_status: Vec<_> = spec
        .stores
        .iter()
        .map(|s| {
            if s.capacity > 0 {
                TermStatus::Ok
            } else {
                TermStatus::NoSupply
            }
        })
        .collect();
    for (_, is_source, idx, port) in terms {
        if port.node >= spec.nodes {
            // Left dangling by a network rebuild until the caller moves it.
            let status = TermStatus::NoSupply;
            if is_source {
                source_status[idx] = status;
            } else {
                store_status[idx] = status;
            }
            continue;
        }
        let seg = segment_of[port.node];
        let status = match segment_tier[seg] {
            None => {
                segment_tier[seg] = Some(port.tier);
                TermStatus::Ok
            }
            Some(t) if t == port.tier => TermStatus::Ok,
            Some(_) => TermStatus::TierConflict,
        };
        if is_source {
            source_status[idx] = status;
        } else {
            store_status[idx] = status;
        }
    }
    // Transformers, terminals and remote links give a tier to segments that
    // nothing feeds directly.
    loop {
        let mut changed = false;
        for link in &spec.links {
            let (sa, sb) = (segment_of[link.a], segment_of[link.b]);
            match link.kind {
                LinkKind::Transformer { high_tier } => {
                    let low = high_tier.saturating_sub(1);
                    match (segment_tier[sa], segment_tier[sb]) {
                        (Some(t), None) if t == high_tier => segment_tier[sb] = Some(low),
                        (None, Some(t)) if t == low => segment_tier[sa] = Some(high_tier),
                        _ => continue,
                    }
                }
                // The bus side never takes a tier.
                LinkKind::Terminal { tier } => {
                    if segment_tier[sa].is_some() {
                        continue;
                    }
                    segment_tier[sa] = Some(tier);
                }
                LinkKind::Remote | LinkKind::Diode => match (segment_tier[sa], segment_tier[sb]) {
                    (Some(t), None) => segment_tier[sb] = Some(t),
                    (None, Some(t)) => segment_tier[sa] = Some(t),
                    _ => continue,
                },
                LinkKind::Cable { .. } => continue,
            }
            changed = true;
        }
        if !changed {
            break;
        }
    }
    Topology {
        segment_of,
        segment_tier,
        source_status,
        store_status,
        directed: spec.links.iter().any(|l| l.kind == LinkKind::Diode),
    }
}

impl Topology {
    pub fn load_status(&self, load: &LoadReq) -> TermStatus {
        let tier = self
            .segment_of
            .get(load.port.node)
            .and_then(|&s| self.segment_tier[s]);
        match tier {
            None => TermStatus::NoSupply,
            Some(t) if t > load.port.tier => TermStatus::Overvoltage,
            Some(t) if t < load.min_tier => TermStatus::TierTooLow,
            Some(_) => TermStatus::Ok,
        }
    }

    /// Whether a link carries energy. A cable below its segment's tier and a
    /// transformer joining the wrong tiers are both out of service.
    pub fn link_usable(&self, link: &Link) -> bool {
        let (ta, tb) = (
            self.segment_tier[self.segment_of[link.a]],
            self.segment_tier[self.segment_of[link.b]],
        );
        match link.kind {
            LinkKind::Cable { rated_tier } => ta.is_none_or(|t| t <= rated_tier),
            LinkKind::Transformer { high_tier } => {
                ta == Some(high_tier) && tb == Some(high_tier.saturating_sub(1))
            }
            LinkKind::Terminal { tier } => ta == Some(tier),
            LinkKind::Remote | LinkKind::Diode => ta.is_some() && ta == tb,
        }
    }
}
