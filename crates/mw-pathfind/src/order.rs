use crate::{graph::cost, Cell, Graph};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dest {
    pub cell: Cell,
    pub hops: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub cell: Cell,
    pub item: Option<u32>,
}

pub fn destinations(
    g: &dyn Graph,
    from: Cell,
    accepts: &dyn Fn(Cell) -> bool,
    blocks: &[Block],
    item: u32,
) -> Vec<Dest> {
    let mut seen: HashSet<Cell> = blocks
        .iter()
        .filter(|b| b.item.is_none_or(|id| id == item))
        .map(|b| b.cell)
        .collect();
    let mut result = Vec::new();
    if !seen.insert(from) || cost(g, from, 1).is_none() {
        return result;
    }
    let mut queue = VecDeque::from([(from, 0u32)]);
    let mut neighbors = Vec::new();
    while let Some((at, hops)) = queue.pop_front() {
        if accepts(at) {
            result.push(Dest { cell: at, hops })
        }
        let Some(next) = hops.checked_add(1) else {
            continue;
        };
        neighbors.clear();
        g.neighbors(at, &mut neighbors);
        for &c in &neighbors {
            if seen.insert(c) && cost(g, c, 1).is_some() {
                queue.push_back((c, next))
            }
        }
    }
    result.sort_unstable_by_key(|d| (d.hops, d.cell));
    result
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestList {
    version: u64,
    pub entries: Vec<Dest>,
}
impl DestList {
    /// Rebuild when the graph, endpoint orientation, or filter revision
    /// changes. Callers use a distinct list for each item.
    pub fn new(
        g: &dyn Graph,
        from: Cell,
        accepts: &dyn Fn(Cell) -> bool,
        blocks: &[Block],
        item: u32,
    ) -> Self {
        Self {
            version: g.version(),
            entries: destinations(g, from, accepts, blocks, item),
        }
    }
    pub fn stale_after(&self, version: u64) -> bool {
        self.version != version
    }
}
