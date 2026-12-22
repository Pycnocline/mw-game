use crate::MAX_EXITS;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindError {
    Cycle(Vec<u32>),
    Unknown,
    TooManyExits,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TunnelGraph {
    edges: BTreeMap<u32, BTreeSet<u32>>,
}

impl TunnelGraph {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn add_node(&mut self, id: u32) {
        self.edges.entry(id).or_default();
    }
    fn endpoints(&self, entrance: u32, exit: u32) -> Result<(), BindError> {
        let Some(next) = self.edges.get(&entrance) else {
            return Err(BindError::Unknown);
        };
        if !self.edges.contains_key(&exit) {
            return Err(BindError::Unknown);
        }
        if !next.contains(&exit) && next.len() >= MAX_EXITS {
            return Err(BindError::TooManyExits);
        }
        Ok(())
    }

    pub fn can_bind(&self, entrance: u32, exit: u32) -> Result<(), BindError> {
        self.endpoints(entrance, exit)?;
        let mut queue = VecDeque::from([exit]);
        let mut parent = BTreeMap::from([(exit, exit)]);
        while let Some(at) = queue.pop_front() {
            if at == entrance {
                let mut path = vec![at];
                let mut prev = at;
                while prev != exit {
                    prev = parent[&prev];
                    path.push(prev)
                }
                path.reverse();
                let first = path.iter().enumerate().min_by_key(|&(_, v)| v).unwrap().0;
                path.rotate_left(first);
                return Err(BindError::Cycle(path));
            }
            for &v in &self.edges[&at] {
                if let std::collections::btree_map::Entry::Vacant(e) = parent.entry(v) {
                    e.insert(at);
                    queue.push_back(v)
                }
            }
        }
        Ok(())
    }
    pub fn bind(&mut self, entrance: u32, exit: u32) -> Result<(), BindError> {
        self.can_bind(entrance, exit)?;
        self.restore_edge(entrance, exit)
    }
    /// For restoring a snapshot, including loops created by external wiring.
    /// Check find_cycles before forwarding.
    pub fn restore_edge(&mut self, entrance: u32, exit: u32) -> Result<(), BindError> {
        self.endpoints(entrance, exit)?;
        self.edges.get_mut(&entrance).unwrap().insert(exit);
        Ok(())
    }
    pub fn unbind(&mut self, entrance: u32, exit: u32) -> bool {
        self.edges
            .get_mut(&entrance)
            .is_some_and(|set| set.remove(&exit))
    }

    /// Enumerate directed simple cycles. Search only vertices able to
    /// reach the chosen root, and never visit a smaller id. Each path is
    /// reported exactly once with its smallest id first.
    ///
    /// A vertex that led nowhere stays blocked until a vertex it waits for is
    /// freed (Johnson, 1975), so the time per reported cycle is linear in the
    /// graph. The order is that of plain depth-first search.
    pub fn find_cycles(&self) -> Vec<Vec<u32>> {
        let mut back: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (&a, next) in &self.edges {
            for &b in next {
                back.entry(b).or_default().push(a)
            }
        }
        // Eliminate the acyclic prefix once, instead of searching it
        // backwards for every possible cycle root.
        let mut indegree: BTreeMap<_, _> = self
            .edges
            .keys()
            .map(|&v| (v, back.get(&v).map_or(0, Vec::len)))
            .collect();
        let mut ready: Vec<_> = indegree
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(&v, _)| v)
            .collect();
        while let Some(v) = ready.pop() {
            for target in &self.edges[&v] {
                let count = indegree.get_mut(target).unwrap();
                *count -= 1;
                if *count == 0 {
                    ready.push(*target)
                }
            }
        }
        let mut result = Vec::new();
        for &root in self.edges.keys().filter(|v| indegree[v] > 0) {
            let mut reach = BTreeSet::from([root]);
            let mut todo = vec![root];
            while let Some(v) = todo.pop() {
                for &u in back.get(&v).into_iter().flatten() {
                    if u >= root && indegree[&u] > 0 && reach.insert(u) {
                        todo.push(u)
                    }
                }
            }
            self.cycles_from(root, &reach, &mut result);
        }
        result
    }

    /// Appends the cycles through `root` that stay inside `reach`, the vertices
    /// able to return to it.
    fn cycles_from(&self, root: u32, reach: &BTreeSet<u32>, result: &mut Vec<Vec<u32>>) {
        let mut blocked = BTreeSet::from([root]);
        let mut waiting: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        let mut path = vec![root];
        // The flag says whether a cycle was closed below this vertex.
        let mut stack = vec![(self.edges[&root].iter(), false)];
        while let Some((next, closed)) = stack.last_mut() {
            match next.next() {
                Some(&v) if v == root => {
                    *closed = true;
                    result.push(path.clone());
                }
                Some(&v) if reach.contains(&v) && blocked.insert(v) => {
                    stack.push((self.edges[&v].iter(), false));
                    path.push(v);
                }
                Some(_) => {}
                None => {
                    let closed = *closed;
                    stack.pop();
                    let v = path.pop().unwrap();
                    if closed {
                        release(v, &mut blocked, &mut waiting);
                        if let Some((_, above)) = stack.last_mut() {
                            *above = true;
                        }
                    } else {
                        for w in self.edges[&v].iter().filter(|w| reach.contains(w)) {
                            waiting.entry(*w).or_default().insert(v);
                        }
                    }
                }
            }
        }
    }
}

/// Unblocks `v` and everything that was waiting for it.
fn release(v: u32, blocked: &mut BTreeSet<u32>, waiting: &mut BTreeMap<u32, BTreeSet<u32>>) {
    let mut todo = vec![v];
    while let Some(v) = todo.pop() {
        if blocked.remove(&v) {
            todo.extend(waiting.remove(&v).into_iter().flatten());
        }
    }
}
