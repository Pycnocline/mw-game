//! Connectivity of usable links (including transformers and zero-capacity links).
//! A tree has exactly one physical path. A cycle, including a parallel edge,
//! requires the original stable residual search.

use crate::{GridSpec, Link, Topology};
use std::borrow::Cow;

/// Only nodes with incident links need pathfinding storage. On sparse
/// grids give them a dense prefix, followed by a distinct ID per island.
/// Keep the original link order for path ties and allocation diagnostics.
pub(super) struct Graph<'a> {
    pub(super) links: Cow<'a, [Link]>,
    pub(super) adj: Vec<Vec<(usize, usize)>>,
    ids: Vec<usize>,
}

impl<'a> Graph<'a> {
    pub(super) fn new(spec: &'a GridSpec, topo: &Topology) -> Self {
        let mut ids = Vec::new();
        let mut links = Cow::Borrowed(spec.links.as_slice());
        let mut nodes = spec.nodes;
        if spec.links.is_empty() {
            nodes = 0;
        } else if spec.links.len() < spec.nodes / 4 {
            ids.resize(spec.nodes, usize::MAX);
            nodes = 0;
            for link in links.to_mut() {
                for endpoint in [&mut link.a, &mut link.b] {
                    let id = &mut ids[*endpoint];
                    if *id == usize::MAX {
                        *id = nodes;
                        nodes += 1;
                    }
                    *endpoint = *id;
                }
            }
            let mut next = nodes;
            for id in &mut ids {
                if *id == usize::MAX {
                    *id = next;
                    next += 1;
                }
            }
        }
        let mut adj = vec![Vec::new(); nodes];
        for (i, link) in links.iter().enumerate() {
            if topo.link_usable(&spec.links[i]) {
                adj[link.a].push((i, link.b));
                adj[link.b].push((i, link.a));
            }
        }
        Self { links, adj, ids }
    }

    pub(super) fn index(&self, node: usize) -> usize {
        self.ids.get(node).copied().unwrap_or(node)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    root: usize,
    pub(super) parent: usize,
    pub(super) edge: usize,
    pub(super) first: usize,
    pub(super) end: usize,
}

pub(super) struct Components {
    nodes: Vec<Vertex>,
    cyclic: Vec<bool>,
}

impl Components {
    pub(super) fn new(adj: &[Vec<(usize, usize)>]) -> Self {
        let unseen = Vertex {
            root: usize::MAX,
            parent: usize::MAX,
            edge: usize::MAX,
            first: 0,
            end: 0,
        };
        let mut nodes = vec![unseen; adj.len()];
        let mut cyclic = vec![false; adj.len()];
        // Iterative depth-first traversal keeps deep trunks off the call stack.
        let mut stack = Vec::new();
        let mut next = 0;
        for root in 0..adj.len() {
            if nodes[root].root != usize::MAX {
                continue;
            }
            nodes[root] = Vertex {
                root,
                first: next,
                ..unseen
            };
            next += 1;
            stack.push((root, 0));
            while let Some((at, index)) = stack.pop() {
                let Some(&(edge, other)) = adj[at].get(index) else {
                    nodes[at].end = next;
                    continue;
                };
                stack.push((at, index + 1));
                if edge == nodes[at].edge {
                    continue;
                }
                if nodes[other].root != usize::MAX {
                    cyclic[root] = true;
                    continue;
                }
                nodes[other] = Vertex {
                    root,
                    parent: at,
                    edge,
                    first: next,
                    end: 0,
                };
                next += 1;
                stack.push((other, 0));
            }
        }
        Self { nodes, cyclic }
    }

    pub(super) fn into_forest(self) -> Option<Vec<Vertex>> {
        (!self.cyclic.contains(&true)).then_some(self.nodes)
    }

    pub(super) fn root(&self, node: usize) -> usize {
        // Nodes beyond the pathfinding prefix form singleton components.
        self.nodes.get(node).map_or(node, |v| v.root)
    }

    pub(super) fn tree(&self, node: usize) -> bool {
        !self.cyclic[self.nodes[node].root]
    }

    fn contains(&self, ancestor: usize, node: usize) -> bool {
        let a = self.nodes[ancestor];
        (a.first..a.end).contains(&self.nodes[node].first)
    }

    // Endpoints on opposite sides of the same tree edge must traverse it.
    pub(super) fn crosses(&self, from: usize, to: usize, edge: usize, a: usize, b: usize) -> bool {
        let child = if self.nodes[a].edge == edge { a } else { b };
        self.contains(child, from) != self.contains(child, to)
    }

    // Fill the same predecessor chain BFS would have found, up to the
    // common ancestor from one end, then back to it from the other.
    pub(super) fn path(&self, mut from: usize, mut to: usize, parent: &mut [(usize, usize)]) {
        while !self.contains(from, to) {
            let v = self.nodes[from];
            parent[v.parent] = (from, v.edge);
            from = v.parent;
        }
        while to != from {
            let v = self.nodes[to];
            parent[to] = (v.parent, v.edge);
            to = v.parent;
        }
    }
}
