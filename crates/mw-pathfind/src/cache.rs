mod routes;

use crate::{components::footprint, search, Cell, Graph, Tree};
use mw_coord::Coord;
use routes::Routes;
use std::collections::{BTreeMap, HashSet};

struct Entry {
    tree: Tree,
    cells: HashSet<Cell>,
    last: u64,
}

// Start and packet first for logarithmic range lookup without rescanning
// the graph to recover the component representative on a hit.
type Key = (Cell, u32, Cell);

/// One cache per graph. Call invalidate with every changed cell, including
/// both endpoints of a changed directed edge. A version bump without an
/// edit list invalidates all entries, so unknown edits never reuse stale data.
pub struct RouteCache {
    cap: usize,
    entries: BTreeMap<Key, Entry>,
    dirty: HashSet<Cell>,
    version: Option<u64>,
    clock: u64,
    hits: u64,
    uncached: Tree,
    routes: Routes,
}

impl RouteCache {
    pub fn new(cap: usize) -> Self {
        Self {
            cap,
            entries: BTreeMap::new(),
            dirty: HashSet::new(),
            version: None,
            clock: 0,
            hits: 0,
            uncached: Tree::default(),
            routes: Routes::new(cap),
        }
    }
    pub fn hits(&self) -> u64 {
        self.hits
    }
    pub fn invalidate(&mut self, changed: &[Cell]) {
        self.dirty.extend(changed);
    }

    fn refresh(&mut self, g: &dyn Graph) {
        let version = g.version();
        if self.dirty.is_empty() {
            if self.version != Some(version) {
                self.entries.clear();
                self.routes.clear();
            }
        } else {
            // A new cell can merge two former components. Both previous
            // footprints must be discarded before the merged tree is built.
            let mut affected = self.dirty.clone();
            let mut neighbors = Vec::new();
            for c in self.dirty.drain() {
                if g.service_ms(c).is_none() {
                    continue;
                }
                neighbors.clear();
                g.neighbors(c, &mut neighbors);
                affected.extend(neighbors.iter().copied());
            }
            self.entries.retain(|_, e| e.cells.is_disjoint(&affected));
            self.routes.forget(&affected);
        }
        self.version = Some(version);
    }
    /// The same route as [`crate::route`], kept until an edit touches a block of
    /// 16 cells a side that its search looked into. Up to `cap` routes are kept,
    /// apart from the trees, and "no route" is remembered as well. The search
    /// stops early for graphs that give [`Graph::local_min_ms`].
    pub fn route(&mut self, g: &dyn Graph, from: Cell, to: Cell, packet: u32) -> Option<Vec<Cell>> {
        self.refresh(g);
        let (path, hit) = self.routes.get(g, (from, to, packet));
        self.hits = self.hits.saturating_add(hit.into());
        path
    }
    pub fn tree(&mut self, g: &dyn Graph, from: Cell, packet: u32) -> &Tree {
        if self.cap == 0 {
            self.uncached = search(g, from, packet);
            return &self.uncached;
        }
        self.refresh(g);
        self.clock = self.clock.saturating_add(1);
        let range = (from, packet, [Coord::MIN; 3])..=(from, packet, [Coord::MAX; 3]);
        if let Some((&key, _)) = self.entries.range(range).next() {
            self.hits = self.hits.saturating_add(1);
            let entry = self.entries.get_mut(&key).unwrap();
            entry.last = self.clock;
            return &entry.tree;
        }
        if self.entries.len() >= self.cap {
            if let Some((&key, _)) = self.entries.iter().min_by_key(|(_, e)| e.last) {
                self.entries.remove(&key);
            }
        }
        let (id, cells) = footprint(g, from);
        &self
            .entries
            .entry((from, packet, id))
            .or_insert_with(|| Entry {
                tree: search(g, from, packet),
                cells,
                last: self.clock,
            })
            .tree
    }
}
