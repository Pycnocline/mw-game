//! Retain the node of a removed through-cable until the identical block returns.
//! Edge IDs stay in coordinate order, exactly as in a full cable rebuild.
use super::Grid;
use crate::{build_topology, Link, LinkKind};
use std::sync::{Arc, Weak};

#[derive(Clone, Debug)]
pub(crate) struct Detached {
    node: usize,
    edges: [usize; 2],
    links: [Link; 2],
}

impl Grid {
    /// Identity of the current node/edge layout. A host keeping a reverse
    /// index can compare this weak reference without retaining an old grid.
    pub fn layout_token(&self) -> Weak<()> {
        Arc::downgrade(&self.layout)
    }

    /// Identity of the variable allocation inputs, valid with [Grid::layout_token].
    /// Weak observers are detached when availability or stored energy changes.
    /// A cloned grid shares the token until the first divergent write.
    pub fn supply_token(&self) -> Weak<()> {
        Arc::downgrade(&self.supply)
    }

    /// 比较此前取得的拓扑凭据，无需每帧增加和释放一次弱引用。
    pub fn same_layout(&self, token: &Weak<()>) -> bool {
        token.as_ptr() == Arc::as_ptr(&self.layout)
    }

    /// 比较此前取得的供给凭据。仅与相同拓扑的供电决定一起使用。
    pub fn same_supply(&self, token: &Weak<()>) -> bool {
        token.as_ptr() == Arc::as_ptr(&self.supply)
    }

    pub(crate) fn detached_edges(&self) -> Option<[usize; 2]> {
        self.detached.as_ref().map(|gap| gap.edges)
    }

    /// Isolate one terminal-free degree-two cable node. Reject stale or
    /// partial edits before touching either link. Other nodes keep their IDs.
    pub fn unplug_cable_block(&mut self, node: usize, edges: [usize; 2]) -> bool {
        let [a, b] = edges;
        if self.deferred.is_some()
            || self.detached.is_some()
            || a >= b
            || b >= self.spec.links.len()
            || node >= self.spec.nodes
        {
            return false;
        }
        // Without a prior electrical certificate (e.g. ordinary event
        // dispatch), still preserve IDs and avoid reattaching every machine.
        // In that case validate the whole junction and rebuild connectivity.
        if self.cycle.is_none() {
            self.cycle = crate::mesh::Cycle::simple(self);
        }
        if let Some(cycle) = &self.cycle {
            if !cycle.can_detach(node, edges) {
                return false;
            }
        } else if self.spec.sources.iter().any(|s| s.port.node == node)
            || self.spec.stores.iter().any(|s| s.port.node == node)
            || self
                .spec
                .links
                .iter()
                .filter(|l| l.a == node || l.b == node)
                .count()
                != 2
        {
            return false;
        }
        let links = &mut self.spec.links;
        let pair = [links[a], links[b]];
        if !pair.iter().all(|l| {
            (l.a == node || l.b == node) && l.a != l.b && matches!(l.kind, LinkKind::Cable { .. })
        }) {
            return false;
        }
        // Copy each suffix element at most once, even for adjacent holes.
        let n = links.len();
        links.copy_within(a + 1..b, a);
        links.copy_within(b + 1.., b - 1);
        links.truncate(n - 2);
        self.detached = Some(Detached {
            node,
            edges,
            links: pair,
        });
        self.layout = Arc::new(());
        self.mark_isolated(node, true);
        true
    }

    /// Restore both saved links of the one detached through-cable.
    pub fn restore_cable_block(&mut self, node: usize, edges: [usize; 2]) -> bool {
        let Some(gap) = self.detached.as_ref().filter(|_| self.deferred.is_none()) else {
            return false;
        };
        if (gap.node, gap.edges) != (node, edges) {
            return false;
        }
        let [a, b] = edges;
        let links = &mut self.spec.links;
        let n = links.len();
        links.extend_from_slice(&gap.links);
        links.copy_within(b - 1..n, b + 1);
        links.copy_within(a..b - 1, a + 1);
        [links[a], links[b]] = gap.links;
        self.detached = None;
        self.layout = Arc::new(());
        self.mark_isolated(node, false);
        true
    }

    fn mark_isolated(&mut self, node: usize, open: bool) {
        if self.cycle.is_none() {
            self.topo = build_topology(&self.spec);
            return;
        }
        // The only remaining powered component uses its minimum node as
        // representative. Only removing node zero moves that representative.
        let topo = &mut self.topo;
        if node == 0 {
            topo.segment_tier.swap(0, 1);
            topo.segment_of[1..].fill(usize::from(open));
        } else {
            topo.segment_of[node] = if open { node } else { 0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{build_topology, Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};

    fn layout(nodes: usize, pairs: &[(usize, usize)]) -> Grid {
        Grid::new(GridSpec {
            nodes,
            links: pairs
                .iter()
                .map(|&(a, b)| Link {
                    a,
                    b,
                    kind: LinkKind::Cable { rated_tier: 2 },
                    capacity: 100,
                })
                .collect(),
            sources: vec![Source {
                port: Port {
                    node: 1,
                    tier: 2,
                    width: 1,
                    seq: 0,
                },
                priority: 0,
                kind: SourceKind::Fuel,
                max_output: 80,
            }],
            stores: vec![],
        })
    }

    fn verify(grid: &Grid) {
        let expected = build_topology(grid.spec());
        let actual = grid.topology();
        assert_eq!(actual.segment_of, expected.segment_of);
        assert_eq!(actual.segment_tier, expected.segment_tier);
        assert_eq!(actual.source_status, expected.source_status);
        assert_eq!(actual.store_status, expected.store_status);
    }

    #[test]
    fn cold_slot_edits_are_atomic_even_at_first_and_last_indices() {
        let mut grid = layout(5, &[(0, 1), (2, 3), (3, 4), (2, 1), (4, 0)]);
        let before = grid.spec().links.clone();
        let original = grid.layout_token();
        for (node, edges) in [
            (0, [4, 0]),
            (0, [0, 3]),
            (0, [0, 5]),
            (1, [0, 3]),
            (5, [1, 2]),
        ] {
            assert!(!grid.unplug_cable_block(node, edges));
            assert_eq!(grid.spec().links, before);
            assert!(original.ptr_eq(&grid.layout_token()));
        }
        assert!(grid.unplug_cable_block(0, [0, 4]));
        assert!(!original.ptr_eq(&grid.layout_token()));
        assert_eq!(grid.spec().links, before[1..4]);
        verify(&grid);
        let mut copy = grid.clone();
        assert!(!grid.restore_cable_block(0, [0, 3]));
        assert!(!grid.unplug_cable_block(3, [0, 1]));
        assert!(grid.restore_cable_block(0, [0, 4]));
        verify(&grid);
        assert_eq!(grid.spec().links, before);
        copy.set_source_node(0, 0);
        assert!(!copy.restore_cable_block(0, [0, 4]));
        verify(&copy);
    }

    #[test]
    fn cold_branch_cut_preserves_ids_and_splits_the_powered_component() {
        let mut grid = layout(6, &[(2, 1), (0, 1), (3, 4), (4, 5), (2, 3)]);
        let before = grid.spec().links.clone();
        assert!(grid.unplug_cable_block(3, [2, 4]));
        assert_eq!(grid.topology().segment_of, [0, 0, 0, 3, 4, 4]);
        verify(&grid);
        assert!(grid.restore_cable_block(3, [2, 4]));
        assert_eq!(grid.spec().links, before);
        verify(&grid);
    }
}
