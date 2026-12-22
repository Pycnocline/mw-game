//! Single routes, indexed by the blocks their searches looked into.
use crate::{fastest::explore, Cell, Graph};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Start, goal and packet size.
type Key = (Cell, Cell, u32);

struct Kept {
    path: Option<Vec<Cell>>,
    blocks: HashSet<Cell>,
    last: u64,
}

pub(super) struct Routes {
    cap: usize,
    kept: HashMap<Key, Kept>,
    by_block: HashMap<Cell, HashSet<Key>>,
    /// Oldest use first.
    used: BTreeMap<u64, Key>,
    clock: u64,
}

fn block(c: Cell) -> Cell {
    c.map(|v| v >> 4)
}

impl Routes {
    pub(super) fn new(cap: usize) -> Self {
        Self {
            cap,
            kept: HashMap::new(),
            by_block: HashMap::new(),
            used: BTreeMap::new(),
            clock: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        *self = Self::new(self.cap);
    }

    /// The route, and whether it was already known.
    pub(super) fn get(&mut self, g: &dyn Graph, key: Key) -> (Option<Vec<Cell>>, bool) {
        self.clock += 1;
        if let Some(kept) = self.kept.get_mut(&key) {
            self.used.remove(&kept.last);
            kept.last = self.clock;
            self.used.insert(self.clock, key);
            return (kept.path.clone(), true);
        }
        let (from, to, packet) = key;
        let mut seen = HashSet::new();
        let hint = g.local_min_ms().unwrap_or(0);
        let path = explore(g, from, packet, Some(to), hint, Some(&mut seen)).path(to);
        if self.cap == 0 {
            return (path, false);
        }
        if self.kept.len() >= self.cap {
            if let Some((_, oldest)) = self.used.pop_first() {
                self.drop_one(oldest);
            }
        }
        let blocks: HashSet<Cell> = seen.into_iter().map(block).collect();
        for &b in &blocks {
            self.by_block.entry(b).or_default().insert(key);
        }
        self.used.insert(self.clock, key);
        let kept = Kept {
            path: path.clone(),
            blocks,
            last: self.clock,
        };
        self.kept.insert(key, kept);
        (path, false)
    }

    /// Drops every route whose search looked into a block holding one of `cells`.
    pub(super) fn forget(&mut self, cells: &HashSet<Cell>) {
        for b in cells.iter().map(|&c| block(c)) {
            for key in self.by_block.remove(&b).into_iter().flatten() {
                self.drop_one(key);
            }
        }
    }

    fn drop_one(&mut self, key: Key) {
        let Some(kept) = self.kept.remove(&key) else {
            return;
        };
        self.used.remove(&kept.last);
        for b in kept.blocks {
            if let Some(keys) = self.by_block.get_mut(&b) {
                keys.remove(&key);
                if keys.is_empty() {
                    self.by_block.remove(&b);
                }
            }
        }
    }
}
