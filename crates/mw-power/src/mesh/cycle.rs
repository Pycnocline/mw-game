//! Connectivity information for a single cycle, independent of its flows.
use crate::{Grid, GridSpec, Link, LinkKind, LoadReq};
use std::sync::Arc;

// Grid caches only connectivity evidence. A cable-only, connected unicyclic
// graph stays connected after exactly one cycle edge disappears. Topology
// contains segment and terminal information only, never routes or edge IDs.
// Terminal moves and network replacement invalidate this information.
#[derive(Clone, Debug)]
pub(crate) struct Cycle {
    degree: Arc<[u8]>,
    edges: Option<Arc<[bool]>>,
    missing: Option<(usize, Link)>,
}

impl Cycle {
    pub(super) fn new(spec: &GridSpec, loads: &[LoadReq], edges: Option<Arc<[bool]>>) -> Self {
        // Occupied nodes are not through-cables. Include waiting consumers.
        let mut degree = vec![0u8; spec.nodes];
        for l in &spec.links {
            degree[l.a] = degree[l.a].saturating_add(1);
            degree[l.b] = degree[l.b].saturating_add(1);
        }
        Self::exclude_ports(spec, loads, edges, degree)
    }

    fn exclude_ports(
        spec: &GridSpec,
        loads: &[LoadReq],
        edges: Option<Arc<[bool]>>,
        mut degree: Vec<u8>,
    ) -> Self {
        for port in spec
            .sources
            .iter()
            .map(|s| s.port)
            .chain(spec.stores.iter().map(|s| s.port))
            .chain(loads.iter().map(|r| r.port))
        {
            if let Some(d) = degree.get_mut(port.node) {
                *d = 0;
            }
        }
        Self {
            degree: degree.into(),
            edges,
            missing: None,
        }
    }

    // Ordinary event hosts have no production window. Check their simple
    // cable loop once on the first edit, without granting any power.
    pub(crate) fn simple(grid: &Grid) -> Option<Self> {
        let spec = grid.spec();
        if spec.nodes != spec.links.len() || grid.topology().segment_of.iter().any(|&s| s != 0) {
            return None;
        }
        let mut degree = vec![0u8; spec.nodes];
        for link in &spec.links {
            if link.a == link.b || !matches!(link.kind, LinkKind::Cable { .. }) {
                return None;
            }
            for node in [link.a, link.b] {
                if degree[node] == 2 {
                    return None;
                }
                degree[node] += 1;
            }
        }
        Some(Self::exclude_ports(spec, &[], None, degree))
    }

    // 一次闭环求解对应一个独立分配的度表。合法拆接只改变缺口，保留其身份。
    pub(crate) fn key(&self) -> std::sync::Weak<[u8]> {
        Arc::downgrade(&self.degree)
    }

    pub(crate) fn cut(&self) -> Option<usize> {
        self.missing.map(|(index, _)| index)
    }

    pub(crate) fn can_detach(&self, node: usize, edges: [usize; 2]) -> bool {
        self.missing.is_none()
            && self.degree.get(node) == Some(&2)
            && self
                .edges
                .as_ref()
                .is_none_or(|mask| edges.iter().all(|&e| mask[e]))
    }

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
