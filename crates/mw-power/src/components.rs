//! Connectivity of usable links (including transformers and zero-capacity links).
//! A tree has exactly one physical path. A cycle, including a parallel edge,
//! requires the original stable residual search.

#[derive(Clone, Copy)]
struct Vertex {
    root: usize,
    parent: usize,
    edge: usize,
    first: usize,
    end: usize,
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

    pub(super) fn root(&self, node: usize) -> usize {
        self.nodes[node].root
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
